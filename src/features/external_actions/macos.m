#import <AppKit/AppKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

void ms_png_applications(void *out, void (*append)(void *, const char *, const char *)) {
    @autoreleasepool {
        NSArray *urls = [NSWorkspace.sharedWorkspace URLsForApplicationsToOpenContentType:UTTypePNG];
        for (NSURL *url in urls) {
            if (!url.fileURL || !url.path.isAbsolutePath) continue;
            NSString *name = [NSFileManager.defaultManager displayNameAtPath:url.path];
            if ([name.pathExtension.lowercaseString isEqual:@"app"]) name = name.stringByDeletingPathExtension;
            if (name.length && url.fileSystemRepresentation) append(out, name.UTF8String, url.fileSystemRepresentation);
        }
    }
}
