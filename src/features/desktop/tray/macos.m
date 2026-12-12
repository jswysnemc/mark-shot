#import <AppKit/AppKit.h>

extern void ms_menu_populate(const void *context, void *parent);
extern void ms_menu_select(const void *context, size_t index);

@interface MSDesktopMenu : NSObject <NSMenuDelegate>
@property const void *context;
@property(strong) NSStatusItem *item;
@end

static MSDesktopMenu *desktopMenu;

@implementation MSDesktopMenu
- (void)menuNeedsUpdate:(NSMenu *)menu {
    [menu removeAllItems];
    if (self.context) ms_menu_populate(self.context, (__bridge void *)menu);
}

- (void)selectItem:(NSMenuItem *)item {
    if (self.context && item.enabled && item.tag >= 0) ms_menu_select(self.context, item.tag);
}
@end

bool ms_menu_install(const void *context, const uint8_t *png, size_t length) {
    __block bool installed = false;
    dispatch_sync(dispatch_get_main_queue(), ^{
        NSImage *icon = [[NSImage alloc] initWithData:[NSData dataWithBytes:png length:length]];
        if (!icon) return;
        NSStatusItem *item = [NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
        if (!item.button) {
            if (item) [NSStatusBar.systemStatusBar removeStatusItem:item];
            return;
        }
        desktopMenu = [MSDesktopMenu new];
        desktopMenu.context = context;
        desktopMenu.item = item;
        icon.size = NSMakeSize(16, 16);
        item.button.image = icon;
        item.button.toolTip = @"Mark Shot";
        NSMenu *menu = [[NSMenu alloc] initWithTitle:@"Mark Shot"];
        menu.autoenablesItems = NO;
        menu.delegate = desktopMenu;
        item.menu = menu;
        installed = true;
    });
    return installed;
}

void *ms_menu_append(void *parent, const uint8_t *text, size_t length, NSInteger tag, bool enabled) {
    NSMenu *menu = (__bridge NSMenu *)parent;
    if (tag == -2) {
        [menu addItem:NSMenuItem.separatorItem];
        return NULL;
    }
    NSString *title = [[NSString alloc] initWithBytes:text length:length encoding:NSUTF8StringEncoding];
    NSMenuItem *item = [menu addItemWithTitle:title action:NULL keyEquivalent:@""];
    if (tag == -1) {
        item.submenu = [[NSMenu alloc] initWithTitle:title];
        item.submenu.autoenablesItems = NO;
        return (__bridge void *)item.submenu;
    }
    item.tag = tag;
    item.enabled = enabled;
    item.target = desktopMenu;
    item.action = @selector(selectItem:);
    return NULL;
}

void ms_menu_remove(void) {
    dispatch_sync(dispatch_get_main_queue(), ^{
        if (!desktopMenu) return;
        desktopMenu.context = NULL;
        NSStatusItem *item = desktopMenu.item;
        item.menu.delegate = nil;
        [item.menu cancelTracking];
        [NSStatusBar.systemStatusBar removeStatusItem:item];
        desktopMenu = nil;
    });
}
