#import <AppKit/AppKit.h>
#import "capture.h"
#import <unistd.h>

bool ms_macos_screen_access(void) {
    return CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess();
}

void MSCaptureError(char *error, NSString *message) {
    snprintf(error, 512, "%s", (message ?: @"ScreenCaptureKit error").UTF8String);
}

SCShareableContent *MSShareableContent(char *error) {
    dispatch_semaphore_t ready = dispatch_semaphore_create(0);
    __block SCShareableContent *content;
    __block NSError *failure;
    [SCShareableContent getShareableContentExcludingDesktopWindows:YES onScreenWindowsOnly:NO
        completionHandler:^(SCShareableContent *snapshot, NSError *reason) {
            content = snapshot;
            failure = reason;
            dispatch_semaphore_signal(ready);
        }];
    if (dispatch_semaphore_wait(ready, dispatch_time(DISPATCH_TIME_NOW, 15 * NSEC_PER_SEC))) {
        MSCaptureError(error, @"ScreenCaptureKit display discovery timed out");
        return nil;
    }
    if (!content) MSCaptureError(error, failure.localizedDescription);
    return content;
}

static SCRunningApplication *current_process(SCShareableContent *content) {
    for (SCRunningApplication *app in content.applications) {
        if (app.processID == getpid()) return app;
    }
    for (SCWindow *window in content.windows) {
        if (window.owningApplication.processID == getpid()) return window.owningApplication;
    }
    return nil;
}

SCContentFilter *MSDisplayFilter(SCShareableContent *content, CGDirectDisplayID display,
                                 bool panel, char *error) {
    for (SCDisplay *screen in content.displays) {
        if (screen.displayID != display) continue;
        SCRunningApplication *app = current_process(content);
        if (!app && panel) {
            dispatch_semaphore_t ready = dispatch_semaphore_create(0);
            __block SCRunningApplication *local;
            [SCShareableContent getCurrentProcessShareableContentWithCompletionHandler:
                ^(SCShareableContent *own, NSError *failure) {
                    (void)failure;
                    local = current_process(own);
                    dispatch_semaphore_signal(ready);
                }];
            if (dispatch_semaphore_wait(ready, dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC)) || !local) {
                MSCaptureError(error, @"无法排除控制面板 / Cannot exclude the capture controls");
                return nil;
            }
            app = local;
        }
        if (app) {
            return [[SCContentFilter alloc] initWithDisplay:screen excludingApplications:@[app]
                                            exceptingWindows:@[]];
        }
        return [[SCContentFilter alloc] initWithDisplay:screen excludingWindows:@[]];
    }
    MSCaptureError(error, @"显示器已断开 / Display removed");
    return nil;
}

SCStreamConfiguration *MSPixelConfiguration(SCContentFilter *filter, bool cursor) {
    SCStreamConfiguration *config = [SCStreamConfiguration new];
    config.width = llround(filter.contentRect.size.width * filter.pointPixelScale);
    config.height = llround(filter.contentRect.size.height * filter.pointPixelScale);
    config.showsCursor = cursor;
    config.colorSpaceName = kCGColorSpaceSRGB;
    config.pixelFormat = kCVPixelFormatType_32BGRA;
    config.captureResolution = SCCaptureResolutionBest;
    config.ignoreShadowsSingleWindow = YES;
    config.ignoreGlobalClipSingleWindow = YES;
    config.backgroundColor = CGColorGetConstantColor(kCGColorClear);
    return config;
}

static SCContentFilter *window_filter(SCShareableContent *content, CGWindowID window, char *error) {
    for (SCWindow *candidate in content.windows) {
        if (candidate.windowID == window && candidate.isOnScreen) {
            return [[SCContentFilter alloc] initWithDesktopIndependentWindow:candidate];
        }
    }
    MSCaptureError(error, @"活动窗口已关闭或不可采集 / Active window unavailable");
    return nil;
}

void *ms_macos_filters(const uint32_t *ids, size_t count, bool window, bool panel, char *error) {
    @autoreleasepool {
        SCShareableContent *content = MSShareableContent(error);
        if (!content) return NULL;
        NSMutableArray *filters = [NSMutableArray arrayWithCapacity:count];
        for (size_t i = 0; i < count; ++i) {
            SCContentFilter *filter = window ? window_filter(content, ids[i], error)
                                             : MSDisplayFilter(content, ids[i], panel, error);
            if (!filter) return NULL;
            [filters addObject:filter];
        }
        return (void *)CFBridgingRetain([filters copy]);
    }
}

void ms_macos_release_filters(void *filters) {
    CFRelease(filters);
}

@interface MSFrozenImage : NSObject
@property(strong) id image;
@property(strong) NSError *failure;
@end
@implementation MSFrozenImage
@end

typedef uint8_t *(*MSAllocate)(void *, uint32_t, uint32_t, float);

static bool draw_image(CGImageRef image, float scale, MSAllocate allocate, void *context) {
    size_t width = CGImageGetWidth(image), height = CGImageGetHeight(image);
    if (!width || !height || width > INT32_MAX / 4 || height > INT32_MAX) return false;
    uint8_t *pixels = allocate(context, width, height, scale);
    if (!pixels) return false;
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef bitmap = CGBitmapContextCreate(pixels, width, height, 8, width * 4, space,
                                               kCGBitmapByteOrder32Big | kCGImageAlphaPremultipliedLast);
    CGColorSpaceRelease(space);
    if (!bitmap) return false;
    CGContextSetBlendMode(bitmap, kCGBlendModeCopy);
    CGContextDrawImage(bitmap, CGRectMake(0, 0, width, height), image);
    CGContextRelease(bitmap);
    return true;
}

bool ms_macos_snapshot(void *raw, bool cursor, MSAllocate allocate, void *context, char *error) {
    @autoreleasepool {
        NSArray<SCContentFilter *> *filters = (__bridge NSArray *)raw;
        NSMutableArray<MSFrozenImage *> *images = [NSMutableArray arrayWithCapacity:filters.count];
        dispatch_group_t group = dispatch_group_create();
        for (SCContentFilter *filter in filters) {
            MSFrozenImage *frame = [MSFrozenImage new];
            [images addObject:frame];
            dispatch_group_enter(group);
            [SCScreenshotManager captureImageWithFilter:filter
                configuration:MSPixelConfiguration(filter, cursor)
                completionHandler:^(CGImageRef image, NSError *reason) {
                    frame.image = (__bridge id)image;
                    frame.failure = reason;
                    dispatch_group_leave(group);
                }];
        }
        if (dispatch_group_wait(group, dispatch_time(DISPATCH_TIME_NOW, 10 * NSEC_PER_SEC))) {
            MSCaptureError(error, @"ScreenCaptureKit screenshot timed out");
            return false;
        }
        for (NSUInteger i = 0; i < images.count; ++i) {
            MSFrozenImage *frame = images[i];
            if (!frame.image || frame.failure) {
                MSCaptureError(error, frame.failure.localizedDescription);
                return false;
            }
            if (!draw_image((__bridge CGImageRef)frame.image, filters[i].pointPixelScale,
                            allocate, context)) {
                MSCaptureError(error, @"Cannot create an RGBA screenshot");
                return false;
            }
        }
        return true;
    }
}

bool ms_macos_try_display(uint32_t display, float scale, bool cursor,
                          MSAllocate allocate, void *context) {
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 260000
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wunguarded-availability-new"
    if ([SCScreenshotManager respondsToSelector:
            @selector(captureScreenshotWithRect:configuration:completionHandler:)]) {
        @autoreleasepool {
            if (!NSThread.isMainThread || NSApp.windows.count || NSScreen.screens.count != 1 ||
                display != CGMainDisplayID() || !CGPreflightScreenCaptureAccess()) return false;
            CGRect bounds = CGDisplayBounds(display);
            if (CGRectIsEmpty(bounds)) return false;
            SCScreenshotConfiguration *config = [SCScreenshotConfiguration new];
            config.showsCursor = cursor;
            config.dynamicRange = SCScreenshotDynamicRangeSDR;
            config.width = llround(bounds.size.width * scale);
            config.height = llround(bounds.size.height * scale);
            dispatch_semaphore_t ready = dispatch_semaphore_create(0);
            __block SCScreenshotOutput *result;
            [SCScreenshotManager captureScreenshotWithRect:bounds configuration:config
                completionHandler:^(SCScreenshotOutput *output, NSError *failure) {
                    if (!failure) result = output;
                    dispatch_semaphore_signal(ready);
                }];
            if (dispatch_semaphore_wait(ready, dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC)))
                return false;
            CGImageRef image = result.sdrImage;
            if (!image || CGImageGetWidth(image) != (size_t)config.width ||
                CGImageGetHeight(image) != (size_t)config.height ||
                !CGRectEqualToRect(bounds, CGDisplayBounds(display))) return false;
            return draw_image(image, scale, allocate, context);
        }
    }
#pragma clang diagnostic pop
#else
    (void)display; (void)scale; (void)cursor; (void)allocate; (void)context;
#endif
    return false;
}
