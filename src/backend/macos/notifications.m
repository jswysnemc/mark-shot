#import <Foundation/Foundation.h>
#import <UserNotifications/UserNotifications.h>

bool ms_notify(const char *title, const char *body, void *context,
               void (*finish)(void *, const char *)) {
    @autoreleasepool {
        if (!NSBundle.mainBundle.bundleIdentifier.length ||
            ![NSBundle.mainBundle.bundleURL.pathExtension isEqual:@"app"]) return false;
        UNUserNotificationCenter *center = UNUserNotificationCenter.currentNotificationCenter;
        UNMutableNotificationContent *content = [UNMutableNotificationContent new];
        content.title = @(title);
        content.body = @(body);
        [center requestAuthorizationWithOptions:UNAuthorizationOptionAlert
                              completionHandler:^(BOOL granted, NSError *error) {
            if (!granted || error) {
                finish(context, error.localizedDescription.UTF8String ?: "notification permission denied");
                return;
            }
            UNNotificationRequest *request = [UNNotificationRequest
                requestWithIdentifier:NSUUID.UUID.UUIDString content:content trigger:nil];
            [center addNotificationRequest:request withCompletionHandler:^(NSError *failure) {
                finish(context, failure.localizedDescription.UTF8String);
            }];
        }];
        return true;
    }
}
