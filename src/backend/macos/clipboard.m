#import <AppKit/AppKit.h>

static BOOL writeItem(NSPasteboard *board, NSData *data, BOOL image, double scale) {
    NSPasteboardItem *item = [NSPasteboardItem new];
    if (image) {
        NSBitmapImageRep *bitmap = [NSBitmapImageRep imageRepWithData:data];
        if (!bitmap || ![item setData:data forType:NSPasteboardTypePNG]) return NO;
        bitmap.size = NSMakeSize(bitmap.pixelsWide / scale, bitmap.pixelsHigh / scale);
        NSData *tiff = bitmap.TIFFRepresentation;
        if (tiff) [item setData:tiff forType:NSPasteboardTypeTIFF];
    } else {
        NSString *text = [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
        if (!text || ![item setString:text forType:NSPasteboardTypeString]) return NO;
    }
    [board clearContents];
    return [board writeObjects:@[item]];
}

static NSData *readItem(NSPasteboard *board, unsigned kind, size_t limit) {
    NSData *data;
    switch (kind) {
        case 0:
            data = [[board stringForType:NSPasteboardTypeString] dataUsingEncoding:NSUTF8StringEncoding];
            break;
        case 1: {
            data = [board dataForType:NSPasteboardTypePNG];
            if (!data) {
                NSData *source = [board dataForType:NSPasteboardTypeTIFF] ?: [board dataForType:@"public.jpeg"];
                if (!source || source.length > limit) return nil;
                NSBitmapImageRep *bitmap = [NSBitmapImageRep imageRepWithData:source];
                if (!bitmap || bitmap.pixelsHigh <= 0 || bitmap.pixelsWide <= 0 ||
                    bitmap.pixelsWide > (128 * 1024 * 1024) / bitmap.pixelsHigh) return nil;
                data = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
            }
            break;
        }
        case 2: data = [board dataForType:NSPasteboardTypeHTML]; break;
        case 3: data = [board dataForType:NSPasteboardTypeRTF]; break;
        case 4: {
            NSMutableArray *files = [NSMutableArray array];
            for (NSPasteboardItem *item in board.pasteboardItems) {
                NSString *value = [item stringForType:NSPasteboardTypeFileURL];
                if (!value) continue;
                NSURL *url = [NSURL URLWithString:value];
                if (!url.isFileURL || !url.path.isAbsolutePath ||
                    (url.host.length && ![url.host isEqual:@"localhost"])) continue;
                if (files.count >= 256 || url.path.length > 32768) return nil;
                [files addObject:url.path];
            }
            data = [NSJSONSerialization dataWithJSONObject:files options:0 error:nil];
            break;
        }
        default: return nil;
    }
    return data.length <= limit ? data : nil;
}

static NSObject *clipLock(void) {
    static NSObject *lock;
    static dispatch_once_t once;
    dispatch_once(&once, ^{ lock = [NSObject new]; });
    return lock;
}

const void *ms_clip_open(bool isolated) {
    @autoreleasepool {
        @synchronized (clipLock()) {
            NSPasteboard *board = isolated ? NSPasteboard.pasteboardWithUniqueName
                                          : NSPasteboard.generalPasteboard;
            return CFBridgingRetain(board);
        }
    }
}

void ms_clip_close(const void *handle, bool isolated) {
    @autoreleasepool {
        @synchronized (clipLock()) {
            NSPasteboard *board = CFBridgingRelease(handle);
            if (isolated) [board releaseGlobally];
        }
    }
}

static bool withBoard(const void *handle, bool (^operation)(NSPasteboard *)) {
    if (!handle) return false;
    @autoreleasepool {
        @synchronized (clipLock()) {
            @try {
                return operation((__bridge NSPasteboard *)handle);
            } @catch (NSException *exception) {
                return false;
            }
        }
    }
}

bool ms_clip_write(const void *handle, const void *bytes, size_t length, bool image, double scale) {
    return withBoard(handle, ^bool(NSPasteboard *board) {
        return writeItem(board, [NSData dataWithBytes:bytes length:length], image, scale);
    });
}

bool ms_clip_read(const void *handle, unsigned kind, size_t limit, void *out,
                  void (*copy)(void *, const void *, size_t)) {
    return withBoard(handle, ^bool(NSPasteboard *board) {
        NSData *data = readItem(board, kind, limit);
        if (!data) return false;
        if (data.length) copy(out, data.bytes, data.length);
        return true;
    });
}

unsigned ms_clip_sequence(const void *handle) {
    __block unsigned count = 0;
    withBoard(handle, ^bool(NSPasteboard *board) {
        count = (unsigned)board.changeCount;
        return true;
    });
    return count;
}
