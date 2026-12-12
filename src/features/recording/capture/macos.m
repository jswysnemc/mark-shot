#import "../../../backend/macos/capture.h"
#import "macos_audio.h"

@interface MSRecordingSink : NSObject <SCStreamDelegate, SCStreamOutput>
@property(nonatomic, strong) NSCondition *ready;
@property(nonatomic, strong) id image;
@property(nonatomic, strong) dispatch_queue_t queue;
@property(nonatomic, strong) MSRecordingAudio *systemAudio;
@property(nonatomic, strong) MSRecordingAudio *microphone;
@property(nonatomic, strong) NSString *failure;
@end

@implementation MSRecordingSink
- (instancetype)init {
    if ((self = [super init])) {
        _ready = [NSCondition new];
        _queue = dispatch_queue_create("mark-shot.recording", DISPATCH_QUEUE_SERIAL);
    }
    return self;
}

- (void)stream:(SCStream *)stream didStopWithError:(NSError *)error {
    [_ready lock];
    _failure = error.localizedDescription ?: @"ScreenCaptureKit stopped";
    [_ready broadcast];
    [_ready unlock];
}

- (void)stream:(SCStream *)stream didOutputSampleBuffer:(CMSampleBufferRef)sample
        ofType:(SCStreamOutputType)type {
    if (!CMSampleBufferIsValid(sample) || !CMSampleBufferDataIsReady(sample)) return;
    if (type == SCStreamOutputTypeScreen) {
        NSArray *attachments = (__bridge NSArray *)CMSampleBufferGetSampleAttachmentsArray(sample, false);
        NSNumber *status = attachments.firstObject[SCStreamFrameInfoStatus];
        CVImageBufferRef image = CMSampleBufferGetImageBuffer(sample);
        if (!image || !status || (status.integerValue != SCFrameStatusComplete &&
                                  status.integerValue != SCFrameStatusStarted)) return;
        [_ready lock];
        _image = (__bridge id)image;
        [_ready signal];
        [_ready unlock];
    } else if (type == SCStreamOutputTypeAudio || type == SCStreamOutputTypeMicrophone) {
        MSRecordingAudio *source = type == SCStreamOutputTypeAudio ? _systemAudio : _microphone;
        [_ready lock];
        if (source.pending.count < 96) {
            [source.pending addObject:(__bridge id)sample];
        } else {
            _failure = @"Recording audio queue overflow";
            [_ready signal];
        }
        [_ready unlock];
    }
}
@end

@interface MSRecording : NSObject
@property(nonatomic) CGDirectDisplayID display;
@property(nonatomic) CGSize bounds;
@property(nonatomic) CGSize pixels;
@property(nonatomic, strong) SCContentFilter *filter;
@property(nonatomic, strong) SCStreamConfiguration *config;
@property(nonatomic, strong) SCStream *stream;
@property(nonatomic, strong) MSRecordingSink *sink;
@end
@implementation MSRecording
@end

static CGSize mode_pixels(CGDirectDisplayID display) {
    CGDisplayModeRef mode = CGDisplayCopyDisplayMode(display);
    if (!mode) return CGSizeZero;
    CGSize size = CGSizeMake(CGDisplayModeGetPixelWidth(mode), CGDisplayModeGetPixelHeight(mode));
    CGDisplayModeRelease(mode);
    return size;
}

static bool check_display(MSRecording *recording, char *error) {
    CGDirectDisplayID display = recording.display;
    if (!CGDisplayIsActive(display)) {
        MSCaptureError(error, @"录制显示器已断开 / Recording display removed");
        return false;
    }
    if (!CGSizeEqualToSize(recording.bounds, CGDisplayBounds(display).size) ||
        !CGSizeEqualToSize(recording.pixels, mode_pixels(display))) {
        MSCaptureError(error, @"录制显示器分辨率已改变 / Recording display resolution changed");
        return false;
    }
    return true;
}

static bool transition(SCStream *stream, bool start, char *error) {
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    __block NSError *failure;
    void (^complete)(NSError *) = ^(NSError *reason) {
        failure = reason;
        dispatch_semaphore_signal(done);
    };
    if (start) [stream startCaptureWithCompletionHandler:complete];
    else [stream stopCaptureWithCompletionHandler:complete];
    if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 10 * NSEC_PER_SEC))) {
        MSCaptureError(error, @"ScreenCaptureKit recording transition timed out");
        return false;
    }
    if (failure) MSCaptureError(error, failure.localizedDescription);
    return !failure;
}

static bool begin(MSRecording *recording, char *error) {
    if (!check_display(recording, error)) return false;
    MSRecordingSink *sink = [MSRecordingSink new];
    SCStreamConfiguration *config = recording.config;
    SCStream *stream = [[SCStream alloc] initWithFilter:recording.filter configuration:config delegate:sink];
    dispatch_queue_t queue = sink.queue;
    if (config.capturesAudio) sink.systemAudio = [MSRecordingAudio new];
    if (config.captureMicrophone) sink.microphone = [MSRecordingAudio new];
    NSError *failure;
    if (![stream addStreamOutput:sink type:SCStreamOutputTypeScreen sampleHandlerQueue:queue error:&failure] ||
        (config.capturesAudio && ![stream addStreamOutput:sink type:SCStreamOutputTypeAudio
                                       sampleHandlerQueue:queue error:&failure]) ||
        (config.captureMicrophone && ![stream addStreamOutput:sink type:SCStreamOutputTypeMicrophone
                                           sampleHandlerQueue:queue error:&failure])) {
        MSCaptureError(error, failure.localizedDescription);
        return false;
    }
    if (!transition(stream, true, error)) {
        [stream stopCaptureWithCompletionHandler:nil];
        return false;
    }
    recording.sink = sink;
    recording.stream = stream;
    return true;
}

void *ms_macos_record_open(uint32_t display, uint32_t fps, bool cursor, bool systemAudio,
                           bool microphone, bool panel,
                           uint32_t *width, uint32_t *height, char *error) {
    @autoreleasepool {
        if (microphone && !MSAuthorizeMicrophone(error)) return NULL;
        if (!display) display = CGMainDisplayID();
        SCShareableContent *content = MSShareableContent(error);
        if (!content) return NULL;
        MSRecording *recording = [MSRecording new];
        recording.display = display;
        recording.bounds = CGDisplayBounds(display).size;
        recording.pixels = mode_pixels(display);
        recording.filter = MSDisplayFilter(content, display, panel, error);
        if (!recording.filter) return NULL;
        SCStreamConfiguration *config = MSPixelConfiguration(recording.filter, cursor);
        if (config.width < 2 || config.height < 2 || config.width > 32768 || config.height > 32768 ||
            config.width * config.height > 33554432) {
            MSCaptureError(error, @"Recording source exceeds the 128 MiB frame limit");
            return NULL;
        }
        *width = (uint32_t)config.width;
        *height = (uint32_t)config.height;
        config.queueDepth = 3;
        config.minimumFrameInterval = CMTimeMake(1, (int32_t)fps);
        config.capturesAudio = systemAudio;
        config.captureMicrophone = microphone;
        config.excludesCurrentProcessAudio = YES;
        config.sampleRate = 48000;
        config.channelCount = 2;
        recording.config = config;
        if (!begin(recording, error)) return NULL;
        return (void *)CFBridgingRetain(recording);
    }
}

static bool read_frame(CVPixelBufferRef image, uint8_t *pixels, size_t width, size_t height) {
    if (CVPixelBufferGetWidth(image) != width || CVPixelBufferGetHeight(image) != height ||
        CVPixelBufferGetPixelFormatType(image) != kCVPixelFormatType_32BGRA ||
        CVPixelBufferLockBaseAddress(image, kCVPixelBufferLock_ReadOnly) != kCVReturnSuccess) return false;
    const uint8_t *base = CVPixelBufferGetBaseAddress(image);
    size_t stride = CVPixelBufferGetBytesPerRow(image);
    bool valid = base && stride >= width * 4;
    for (size_t y = 0; valid && y < height; ++y) {
        const uint8_t *src = base + y * stride;
        uint8_t *dst = pixels + y * width * 4;
        for (size_t x = 0; x < width * 4; x += 4) {
            dst[x] = src[x + 2];
            dst[x + 1] = src[x + 1];
            dst[x + 2] = src[x];
            dst[x + 3] = 255;
        }
    }
    CVPixelBufferUnlockBaseAddress(image, kCVPixelBufferLock_ReadOnly);
    return valid;
}

int ms_macos_record_next(void *ptr, uint8_t *pixels, size_t length, double timeout, char *error) {
    @autoreleasepool {
        MSRecording *recording = (__bridge MSRecording *)ptr;
        if (!check_display(recording, error)) return -1;
        MSRecordingSink *sink = recording.sink;
        [sink.ready lock];
        if (!sink.image && !sink.failure && timeout > 0) {
            [sink.ready waitUntilDate:[NSDate dateWithTimeIntervalSinceNow:timeout]];
        }
        id image = sink.image;
        sink.image = nil;
        NSString *failure = sink.failure;
        [sink.ready unlock];
        if (failure) {
            MSCaptureError(error, failure);
            return -1;
        }
        if (!image) return 0;
        size_t width = recording.config.width, height = recording.config.height;
        if (width * height * 4 != length ||
            !read_frame((__bridge CVPixelBufferRef)image, pixels, width, height)) {
            MSCaptureError(error, @"Unexpected ScreenCaptureKit frame dimensions or pixel format");
            return -1;
        }
        return 1;
    }
}

int64_t ms_macos_record_host_time(void) {
    CMTime now = CMClockGetTime(CMClockGetHostTimeClock());
    return CMTimeConvertScale(now, NSEC_PER_SEC, kCMTimeRoundingMethod_Default).value;
}

int ms_macos_record_audio(void *ptr, bool microphone, float *samples, size_t capacity,
                          int64_t *pts, char *error) {
    while (true) @autoreleasepool {
        MSRecording *recording = (__bridge MSRecording *)ptr;
        MSRecordingSink *sink = recording.sink;
        [sink.ready lock];
        MSRecordingAudio *source = microphone ? sink.microphone : sink.systemAudio;
        id sample = source.pending.firstObject;
        if (sample) [source.pending removeObjectAtIndex:0];
        NSString *failure = sink.failure;
        [sink.ready unlock];
        if (failure) {
            MSCaptureError(error, failure);
            return -1;
        }
        if (!sample) {
            if (!recording.stream && !sink.systemAudio.pending.count && !sink.microphone.pending.count)
                recording.sink = nil;
            return 0;
        }
        CMSampleBufferRef buffer = (__bridge CMSampleBufferRef)sample;
        int frames = [source read:buffer samples:samples capacity:capacity pts:pts error:error];
        if (frames != 0) return frames;
    }
}

bool ms_macos_record_pause(void *ptr, bool paused, char *error) {
    @autoreleasepool {
        MSRecording *recording = (__bridge MSRecording *)ptr;
        if (!check_display(recording, error)) return false;
        if (paused) {
            if (!recording.stream) return true;
            if (!transition(recording.stream, false, error)) return false;
            dispatch_sync(recording.sink.queue, ^{});
            recording.stream = nil;
            if (!recording.sink.systemAudio && !recording.sink.microphone) recording.sink = nil;
            return true;
        }
        return recording.stream || begin(recording, error);
    }
}

bool ms_macos_record_check(void *ptr, char *error) {
    @autoreleasepool {
        return check_display((__bridge MSRecording *)ptr, error);
    }
}

void ms_macos_record_close(void *ptr) {
    @autoreleasepool {
        MSRecording *recording = CFBridgingRelease(ptr);
        if (recording.stream) [recording.stream stopCaptureWithCompletionHandler:nil];
    }
}

void ms_macos_record_wait(double seconds) {
    @autoreleasepool {
        [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:seconds]];
    }
}
