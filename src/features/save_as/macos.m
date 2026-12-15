#import <AppKit/AppKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

int ms_save_panel(const char *directory, const char *filename, char **path) {
    @autoreleasepool {
        if (!NSThread.isMainThread) return -1;
        [NSApplication sharedApplication];
        NSSavePanel *panel = NSSavePanel.savePanel;
        if (!panel) return -1;
        UTType *jxl = [UTType typeWithFilenameExtension:@"jxl"];
        BOOL preferJxl = [@(filename).pathExtension.lowercaseString isEqualToString:@"jxl"];
        panel.allowedContentTypes = jxl ? (preferJxl ? @[jxl, UTTypePNG] : @[UTTypePNG, jxl]) : @[UTTypePNG];
        panel.canCreateDirectories = YES;
        panel.nameFieldStringValue = @(filename);
        if (directory) panel.directoryURL = [NSURL fileURLWithPath:@(directory) isDirectory:YES];
        [NSApp activate];
        NSModalResponse response = [panel runModal];
        if (response == NSModalResponseCancel) return 0;
        if (response != NSModalResponseOK || !panel.URL.fileURL) return -1;
        const char *selected = panel.URL.fileSystemRepresentation;
        if (!selected) return -1;
        *path = strdup(selected);
        return *path ? 1 : -1;
    }
}
