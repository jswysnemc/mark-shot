#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>

typedef struct {
    uint16_t symbol;
    bool ctrl, shift, alt, logo;
    int32_t result;
} MSBinding;

extern void ms_hotkey_pressed(const void *context, uint32_t index);

static EventHandlerRef handler;
enum { ShortcutCount = 5 };
static EventHotKeyRef shortcuts[ShortcutCount];
static bool pressed[ShortcutCount];
static UInt32 generation;
static const void *reporter;

static OSStatus hotkeyEvent(EventHandlerCallRef next, EventRef event, void *context) {
    (void)next;
    (void)context;
    EventHotKeyID key;
    if (GetEventParameter(event, kEventParamDirectObject, typeEventHotKeyID, NULL,
                          sizeof(key), NULL, &key) != noErr || key.signature != generation ||
        key.id >= ShortcutCount || !shortcuts[key.id] || !reporter) return eventNotHandledErr;
    bool down = GetEventKind(event) == kEventHotKeyPressed;
    if (down && !pressed[key.id]) ms_hotkey_pressed(reporter, key.id);
    pressed[key.id] = down;
    return noErr;
}

static int characterCode(UniChar symbol) {
    TISInputSourceRef source = TISCopyCurrentASCIICapableKeyboardLayoutInputSource();
    if (!source) return -1;
    CFDataRef data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
    int code = -1;
    if (data) {
        const UCKeyboardLayout *layout = (const UCKeyboardLayout *)CFDataGetBytePtr(data);
        for (UInt16 key = 0; key <= kVK_ANSI_Grave; ++key) {
            UInt32 dead = 0;
            UniChar text[4];
            UniCharCount length = 0;
            if (UCKeyTranslate(layout, key, kUCKeyActionDisplay, 0, LMGetKbdType(),
                               kUCKeyTranslateNoDeadKeysMask, &dead, 4, &length, text) == noErr &&
                length == 1 && text[0] == symbol) {
                code = key;
                break;
            }
        }
    }
    CFRelease(source);
    return code;
}

static int keyCode(UniChar symbol) {
    static const UInt16 functions[] = {
        kVK_F1, kVK_F2, kVK_F3, kVK_F4, kVK_F5, kVK_F6, kVK_F7, kVK_F8, kVK_F9, kVK_F10,
        kVK_F11, kVK_F12, kVK_F13, kVK_F14, kVK_F15, kVK_F16, kVK_F17, kVK_F18, kVK_F19, kVK_F20
    };
    if (symbol >= NSF1FunctionKey && symbol <= NSF20FunctionKey) {
        return functions[symbol - NSF1FunctionKey];
    }
    switch (symbol) {
        case 0x1b: return kVK_Escape;
        case 0x0d: return kVK_Return;
        case 0x20: return kVK_Space;
        case 0x09: return kVK_Tab;
        case 0x7f: return kVK_Delete;
        case NSDeleteFunctionKey: return kVK_ForwardDelete;
        case NSInsertFunctionKey: return kVK_Help;
        case NSPrintScreenFunctionKey: return kVK_F13;
        case NSHomeFunctionKey: return kVK_Home;
        case NSEndFunctionKey: return kVK_End;
        case NSPageUpFunctionKey: return kVK_PageUp;
        case NSPageDownFunctionKey: return kVK_PageDown;
        case NSLeftArrowFunctionKey: return kVK_LeftArrow;
        case NSRightArrowFunctionKey: return kVK_RightArrow;
        case NSUpArrowFunctionKey: return kVK_UpArrow;
        case NSDownArrowFunctionKey: return kVK_DownArrow;
        default: return characterCode(symbol);
    }
}

static bool systemShortcut(NSArray *reserved, UInt32 key, UInt32 modifiers) {
    for (NSDictionary *item in reserved) {
        if ([item[(__bridge NSString *)kHISymbolicHotKeyEnabled] boolValue] &&
            [item[(__bridge NSString *)kHISymbolicHotKeyCode] unsignedIntValue] == key &&
            [item[(__bridge NSString *)kHISymbolicHotKeyModifiers] unsignedIntValue] == modifiers)
            return true;
    }
    return false;
}

int32_t ms_hotkeys_install(const void *context, MSBinding *keys, size_t count) {
    if (count != ShortcutCount) return paramErr;
    __block OSStatus status;
    dispatch_sync(dispatch_get_main_queue(), ^{
        EventTypeSpec types[] = {{kEventClassKeyboard, kEventHotKeyPressed},
                                 {kEventClassKeyboard, kEventHotKeyReleased}};
        status = InstallApplicationEventHandler(hotkeyEvent, 2, types, NULL, &handler);
        if (status != noErr) return;
        reporter = context;
        generation++;
        CFArrayRef reserved = NULL;
        CopySymbolicHotKeys(&reserved);
        for (UInt32 i = 0; i < count; i++) {
            MSBinding key = keys[i];
            if (!key.symbol) continue;
            int code = keyCode(key.symbol);
            UInt32 flags = (key.ctrl ? controlKey : 0) | (key.shift ? shiftKey : 0) |
                           (key.alt ? optionKey : 0) | (key.logo ? cmdKey : 0);
            if (code < 0) {
                keys[i].result = paramErr;
            } else if (systemShortcut((__bridge NSArray *)reserved, code, flags)) {
                keys[i].result = eventHotKeyExistsErr;
            } else {
                keys[i].result = RegisterEventHotKey(code, flags, (EventHotKeyID){generation, i},
                    GetApplicationEventTarget(), kEventHotKeyExclusive, &shortcuts[i]);
            }
        }
        if (reserved) CFRelease(reserved);
    });
    return status;
}

void ms_hotkeys_remove(void) {
    dispatch_sync(dispatch_get_main_queue(), ^{
        reporter = NULL;
        if (handler) RemoveEventHandler(handler);
        handler = NULL;
        for (size_t i = 0; i < ShortcutCount; i++) {
            if (shortcuts[i]) UnregisterEventHotKey(shortcuts[i]);
            shortcuts[i] = NULL;
            pressed[i] = false;
        }
    });
}
