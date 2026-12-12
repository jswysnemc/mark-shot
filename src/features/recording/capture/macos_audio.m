#import "macos_audio.h"
#import "../../../backend/macos/capture.h"

bool MSAuthorizeMicrophone(char *error) {
    AVAuthorizationStatus status = [AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
    if (status == AVAuthorizationStatusAuthorized) return true;
    if (status == AVAuthorizationStatusNotDetermined) {
        if (![NSBundle.mainBundle objectForInfoDictionaryKey:@"NSMicrophoneUsageDescription"]) {
            MSCaptureError(error, @"Missing NSMicrophoneUsageDescription");
            return false;
        }
        dispatch_semaphore_t ready = dispatch_semaphore_create(0);
        __block BOOL granted = NO;
        [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL allowed) {
            granted = allowed;
            dispatch_semaphore_signal(ready);
        }];
        if (dispatch_semaphore_wait(ready, dispatch_time(DISPATCH_TIME_NOW, 60 * NSEC_PER_SEC))) {
            MSCaptureError(error, @"Microphone authorization timed out");
            return false;
        }
        if (granted) return true;
    }
    MSCaptureError(error, @"请在「系统设置 → 隐私与安全性 → 麦克风」允许录音 / "
                          @"Enable Microphone access in System Settings → Privacy & Security");
    return false;
}

@implementation MSRecordingAudio {
    AVAudioConverter *_converter;
    AVAudioFormat *_output;
    int64_t _anchor;
    int64_t _converted;
    double _expectedInput;
}

- (instancetype)init {
    if ((self = [super init])) _pending = [NSMutableArray array];
    return self;
}

- (int)read:(CMSampleBufferRef)sample samples:(float *)samples capacity:(size_t)capacity
        pts:(int64_t *)pts error:(char *)error {
    CMTime time = CMSampleBufferGetPresentationTimeStamp(sample);
    if (!CMTIME_IS_NUMERIC(time)) {
        MSCaptureError(error, @"Missing audio timestamp");
        return -1;
    }
    *pts = CMTimeConvertScale(time, NSEC_PER_SEC, kCMTimeRoundingMethod_Default).value;
    const AudioStreamBasicDescription *asbd = CMAudioFormatDescriptionGetStreamBasicDescription(
        CMSampleBufferGetFormatDescription(sample));
    CMItemCount frames = CMSampleBufferGetNumSamples(sample);
    if (!asbd || asbd->mFormatID != kAudioFormatLinearPCM || asbd->mSampleRate <= 0 ||
        frames <= 0 || frames > asbd->mSampleRate || asbd->mChannelsPerFrame > 32) {
        MSCaptureError(error, @"Unsupported recording audio packet");
        return -1;
    }
    AVAudioFormat *format = [[AVAudioFormat alloc] initWithStreamDescription:asbd];
    if (!_output) {
        _output = [[AVAudioFormat alloc] initWithCommonFormat:AVAudioPCMFormatFloat32
            sampleRate:48000 channels:2 interleaved:YES];
    }
    if (![_converter.inputFormat isEqual:format]) {
        _converted = 0;
        _converter = format ? [[AVAudioConverter alloc] initFromFormat:format toFormat:_output] : nil;
        _converter.primeMethod = AVAudioConverterPrimeMethod_None;
    }
    if (!_converter) {
        MSCaptureError(error, @"Cannot convert the current audio device format");
        return -1;
    }
    AVAudioPCMBuffer *input = [[AVAudioPCMBuffer alloc] initWithPCMFormat:format frameCapacity:frames];
    input.frameLength = (AVAudioFrameCount)frames;
    if (!input || CMSampleBufferCopyPCMDataIntoAudioBufferList(
            sample, 0, (int32_t)frames, input.mutableAudioBufferList) != noErr) {
        MSCaptureError(error, @"Cannot read recording audio");
        return -1;
    }
    AVAudioFrameCount length = MIN(capacity / 2, ceil(frames * 48000.0 / format.sampleRate));
    AVAudioPCMBuffer *output = [[AVAudioPCMBuffer alloc] initWithPCMFormat:_output frameCapacity:length];
    __block BOOL supplied = NO;
    NSError *failure;
    AVAudioConverterOutputStatus status = [_converter convertToBuffer:output error:&failure
        withInputFromBlock:^AVAudioBuffer *(AVAudioPacketCount requested, AVAudioConverterInputStatus *state) {
            (void)requested;
            if (supplied) {
                *state = AVAudioConverterInputStatus_NoDataNow;
                return nil;
            }
            supplied = YES;
            *state = AVAudioConverterInputStatus_HaveData;
            return input;
        }];
    if (status == AVAudioConverterOutputStatus_Error) {
        MSCaptureError(error, failure.localizedDescription);
        return -1;
    }
    if (!output.floatChannelData) {
        MSCaptureError(error, @"Missing audio samples");
        return -1;
    }
    if (format.sampleRate != _output.sampleRate) {
        double period = NSEC_PER_SEC / _output.sampleRate;
        double next = _anchor + _converted * period;
        int64_t captured = *pts;
        if (_converted && fabs(captured - _expectedInput) < period / 2 &&
            fabs(captured - next) <= period + 1) {
            *pts = llround(next);
        } else {
            _anchor = captured;
            _converted = 0;
        }
        _expectedInput = captured + frames * (double)NSEC_PER_SEC / format.sampleRate;
        _converted += output.frameLength;
    }
    memcpy(samples, output.floatChannelData[0], output.frameLength * 2 * sizeof(float));
    return (int)output.frameLength;
}
@end
