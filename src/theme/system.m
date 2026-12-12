#import <AppKit/AppKit.h>

bool ms_dark_appearance(void) {
    @autoreleasepool {
        if (NSThread.isMainThread && NSApp) {
            NSAppearanceName appearance = [NSApp.effectiveAppearance
                bestMatchFromAppearancesWithNames:@[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]];
            return [appearance isEqual:NSAppearanceNameDarkAqua];
        }
        return [[NSUserDefaults.standardUserDefaults stringForKey:@"AppleInterfaceStyle"] isEqual:@"Dark"];
    }
}
