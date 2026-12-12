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

static void audio(void) {
    float input[4410], output[10000];
    for (int i = 0; i < 4410; ++i) input[i] = 0.5f * sin(440 * 2 * M_PI * i / 44100);
    AVAudioFormat *format = [[AVAudioFormat alloc] initWithCommonFormat:AVAudioPCMFormatFloat32
        sampleRate:44100 channels:1 interleaved:YES];
    CMBlockBufferRef block;
    assert(CMBlockBufferCreateWithMemoryBlock(NULL, input, sizeof(input), kCFAllocatorNull,
        NULL, 0, sizeof(input), 0, &block) == noErr);
    CMTime now = CMClockGetTime(CMClockGetHostTimeClock());
    CMSampleTimingInfo timing = {CMTimeMake(1, 44100), CMTimeSubtract(now, CMTimeMake(1, 10)), kCMTimeInvalid};
    size_t bytes = sizeof(float);
    CMSampleBufferRef buffer;
    assert(CMSampleBufferCreateReady(NULL, block, format.formatDescription, 4410,
        1, &timing, 1, &bytes, &buffer) == noErr);
    int64_t age = 0;
    char error[512] = {};
    MSRecording *recording = [MSRecording new];
    recording.sink = [MSRecordingSink new];
    recording.converter = [MSRecordingAudio new];
    [recording.sink.audio addObject:(__bridge id)buffer];
    void *ptr = (__bridge void *)recording;
    int frames = ms_macos_record_audio(ptr, output, 10000, &age, error);
    assert(frames > 4650 && frames <= 4800 && age >= 99000);
    float peak = 0;
    for (int i = 0; i < frames; ++i) {
        assert(fabsf(output[2 * i] - output[2 * i + 1]) < 0.001f);
        peak = fmaxf(peak, fabsf(output[2 * i]));
    }
    assert(peak > 0.2f && peak < 0.6f);
    assert(ms_macos_record_audio(ptr, output, 10000, &age, error) == 0);
    assert(!recording.sink && !recording.converter);
    CFRelease(buffer);
    CFRelease(block);
}

int main(void) {
    @autoreleasepool {
        video();
        audio();
    }
}
