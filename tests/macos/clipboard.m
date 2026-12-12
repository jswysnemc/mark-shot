#import <AppKit/AppKit.h>
#include "../../src/backend/macos/clipboard.m"

int main(void) {
    @autoreleasepool {
        NSPasteboard *board = [NSPasteboard pasteboardWithUniqueName];
        NSData *sample = [@"A👩🏽‍💻 中文" dataUsingEncoding:NSUTF8StringEncoding];
        assert(writeItem(board, sample, NO, 1));
        assert([sample isEqual:readItem(board, 0, 1024)]);
        assert(readItem(board, 0, 1) == nil);
        assert(!writeItem(board, sample, YES, 1));
        assert([sample isEqual:readItem(board, 0, 1024)]);
        [board clearContents];
        assert(([board writeObjects:@[[NSURL fileURLWithPath:@"/tmp/路径 二.png"], [NSURL fileURLWithPath:@"/tmp/a.jpg"]]]));
        NSArray *paths = [NSJSONSerialization JSONObjectWithData:readItem(board,4,2048) options:0 error:nil];
        assert([paths isEqual:(@[@"/tmp/路径 二.png", @"/tmp/a.jpg"])]);
        NSBitmapImageRep *bitmap = [[NSBitmapImageRep alloc]
            initWithBitmapDataPlanes:NULL pixelsWide:4 pixelsHigh:2 bitsPerSample:8
            samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace
            bytesPerRow:0 bitsPerPixel:0];
        memset(bitmap.bitmapData, 0, bitmap.bytesPerRow * bitmap.pixelsHigh);
        NSData *png = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        assert(writeItem(board, png, YES, 2));
        assert([png isEqual:readItem(board, 1, 1024)]);
        NSBitmapImageRep *tiff = [NSBitmapImageRep imageRepWithData:[board dataForType:NSPasteboardTypeTIFF]];
        assert(tiff.hasAlpha && tiff.pixelsWide == 4 && tiff.size.width == 2);
        [board releaseGlobally];
    }
}
