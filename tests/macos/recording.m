#import "../../src/backend/macos/capture.m"
#import "../../src/features/recording/capture/macos_audio.m"
#import "../../src/features/recording/capture/macos.m"
#import <assert.h>

static void video(void) {
    uint8_t source[32] = {0, 0, 255, 0, 0, 255, 0, 0, 7, 7, 7, 7, 7, 7, 7, 7,
                          255, 0, 0, 255, 0, 0, 0, 0};
    const uint8_t expected[16] = {255, 0, 0, 255, 0, 255, 0, 255,
                                  0, 0, 255, 255, 0, 0, 0, 255};
    CVPixelBufferRef frame;
    assert(CVPixelBufferCreateWithBytes(NULL, 2, 2, kCVPixelFormatType_32BGRA, source, 16,
                                        NULL, NULL, NULL, &frame) == kCVReturnSuccess);
    uint8_t rgba[16];
    assert(!read_frame(frame, rgba, 3, 2));
    assert(read_frame(frame, rgba, 2, 2));
    assert(memcmp(rgba, expected, sizeof(expected)) == 0);
    CVPixelBufferRelease(frame);
}

static CMSampleBufferRef packet(float *data, int rate, int channels, int frames, CMTime pts) {
    AVAudioFormat *format = [[AVAudioFormat alloc] initWithCommonFormat:AVAudioPCMFormatFloat32
        sampleRate:rate channels:channels interleaved:YES];
    size_t bytes = channels * sizeof(float);
    CMBlockBufferRef block;
    assert(CMBlockBufferCreateWithMemoryBlock(NULL, data, frames * bytes, kCFAllocatorNull,
        NULL, 0, frames * bytes, 0, &block) == noErr);
    CMSampleTimingInfo timing = {CMTimeMake(1, rate), pts, kCMTimeInvalid};
    CMSampleBufferRef buffer;
    assert(CMSampleBufferCreateReady(NULL, block, format.formatDescription, frames,
        1, &timing, 1, &bytes, &buffer) == noErr);
    CFRelease(block);
    return buffer;
}

static void audio(void) {
    float input[4410], stereo[960], output[10000];
    for (int i = 0; i < 4410; ++i) input[i] = 0.5f * sin(440 * 2 * M_PI * i / 44100);
    for (int i = 0; i < 960; ++i) stereo[i] = i % 2 ? -0.25f : 0.5f;
    CMTime time = CMTimeMake(ms_macos_record_host_time() - 100000000, NSEC_PER_SEC);
    CMSampleBufferRef mic = packet(input, 44100, 1, 4410, time);
    CMSampleBufferRef system = packet(stereo, 48000, 2, 480, time);
    char error[512] = {};
    MSRecording *recording = [MSRecording new];
    recording.sink = [MSRecordingSink new];
    recording.sink.microphone = [MSRecordingAudio new];
    recording.sink.systemAudio = [MSRecordingAudio new];
    [recording.sink stream:recording.stream didOutputSampleBuffer:mic ofType:SCStreamOutputTypeMicrophone];
    [recording.sink stream:recording.stream didOutputSampleBuffer:system ofType:SCStreamOutputTypeAudio];
    CFRelease(mic);
    CFRelease(system);
    void *ptr = (__bridge void *)recording;
    int64_t pts;
    assert(ms_macos_record_audio(ptr, false, output, 10000, &pts, error) == 480);
    assert(pts == time.value);
    assert(memcmp(output, stereo, sizeof(stereo)) == 0);
    assert(ms_macos_record_audio(ptr, false, output, 10000, &pts, error) == 0);
    int frames = ms_macos_record_audio(ptr, true, output, 10000, &pts, error);
    assert(frames > 4650 && frames <= 4800 && pts == time.value);
    float peak = 0;
    for (int i = 0; i < frames; ++i) {
        assert(fabsf(output[2 * i] - output[2 * i + 1]) < 0.001f);
        peak = fmaxf(peak, fabsf(output[2 * i]));
    }
    assert(peak > 0.2f && peak < 0.6f);
    assert(ms_macos_record_audio(ptr, true, output, 10000, &pts, error) == 0);
    assert(!recording.sink);
}

static void resampling(void) {
    float input[512] = {}, output[1500];
    MSRecording *recording = [MSRecording new];
    recording.sink = [MSRecordingSink new];
    recording.sink.microphone = [MSRecordingAudio new];
    char error[512] = {};
    int64_t next = 48000;
    for (int i = 0; i < 24; i++) {
        CMTime time = CMTimeMake(44100 + 512 * i + (i >= 12 ? 441 : 0), 44100);
        CMSampleBufferRef mic = packet(input, 44100, 1, 512, time);
        [recording.sink stream:recording.stream didOutputSampleBuffer:mic ofType:SCStreamOutputTypeMicrophone];
        CFRelease(mic);
        int64_t pts;
        int frames = ms_macos_record_audio((__bridge void *)recording, true, output, 1500, &pts, error);
        assert(frames > 0);
        if (i == 12) next = CMTimeConvertScale(time, 48000, kCMTimeRoundingMethod_Default).value;
        assert(llround(pts * 48000.0 / NSEC_PER_SEC) == next);
        next += frames;
    }
}

int main(void) {
    @autoreleasepool {
        video();
        audio();
        resampling();
    }
}
