#import <ScreenCaptureKit/ScreenCaptureKit.h>

bool ms_macos_screen_access(void);

SCShareableContent *MSShareableContent(char *error);

SCContentFilter *MSDisplayFilter(SCShareableContent *content, CGDirectDisplayID display,
                                 bool panel, char *error);

SCStreamConfiguration *MSPixelConfiguration(SCContentFilter *filter, bool cursor);

void MSCaptureError(char *error, NSString *message);
