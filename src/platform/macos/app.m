#import <AppKit/AppKit.h>
#import <ServiceManagement/ServiceManagement.h>
#import "jam.h"
#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <sys/file.h>
#include <unistd.h>

static NSString *const JamShow = @"PumpUpTheJam.ShowSettings";

// Rust 的错误字符串只在下一次调用前有效。
static NSString *JamError(void) {
    const char *text = jam_error();
    return (text ? [NSString stringWithUTF8String:text] : nil) ?: @"配置操作失败。";
}

static void JamAlert(NSString *message) {
    NSAlert *alert = [NSAlert new];
    alert.messageText = @"Pump Up the Jam";
    alert.informativeText = message;
    [NSApp activateIgnoringOtherApps:YES];
    [alert runModal];
}

@interface JamApp : NSObject <NSApplicationDelegate, NSWindowDelegate> {
    JamConfig _config;
    NSWindow *_window;
    NSStatusItem *_status;
    NSTextField *_numbers[5];
    NSPopUpButton *_language;
    NSButton *_centered, *_startup, *_test, *_egg;
    NSMenuItem *_state, *_menuTest, *_menuEgg;
    NSTimer *_timer;
    BOOL _active, _playing, _quitting;
}
@property(nonatomic) BOOL daemon;
@end

@implementation JamApp
- (void)buildWindow {
    _window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 390, 404)
        styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskMiniaturizable
        backing:NSBackingStoreBuffered defer:NO];
    _window.title = @"Pump Up the Jam · 播放设置";
    _window.releasedWhenClosed = NO;
    _window.delegate = self;
    [_window center];
    NSView *view = _window.contentView;
    NSArray *titles = @[@"最小间隔（分钟）", @"最大间隔（分钟）", @"最短播放（秒，至少 20）",
                        @"最长播放（秒）", @"德国彩蛋概率（%）", @"字幕语言"];
    uint32_t values[] = {_config.min_minutes, _config.max_minutes, _config.min_seconds,
                         _config.max_seconds, _config.percent};
    for (int i = 0; i < 6; i++) {
        CGFloat y = 360 - 36 * i;
        NSTextField *label = [NSTextField labelWithString:titles[i]];
        label.frame = NSMakeRect(24, y + 2, 210, 20);
        [view addSubview:label];
        if (i == 5) break;
        NSTextField *field = [NSTextField textFieldWithString:@(values[i]).stringValue];
        field.frame = NSMakeRect(240, y, 126, 24);
        field.accessibilityLabel = titles[i];
        _numbers[i] = field;
        [view addSubview:field];
    }
    _language = [[NSPopUpButton alloc] initWithFrame:NSMakeRect(237, 177, 132, 27) pullsDown:NO];
    [_language addItemsWithTitles:@[@"中英混合", @"中文", @"英文"]];
    [_language selectItemAtIndex:_config.language];
    _language.accessibilityLabel = @"字幕语言";
    [view addSubview:_language];
    _centered = [NSButton checkboxWithTitle:@"固定居中" target:nil action:NULL];
    _startup = [NSButton checkboxWithTitle:@"登录时启动" target:nil action:NULL];
    _centered.state = _config.centered ? NSControlStateValueOn : NSControlStateValueOff;
    _startup.state = _config.startup ? NSControlStateValueOn : NSControlStateValueOff;
    _centered.frame = NSMakeRect(23, 141, 155, 24);
    _startup.frame = NSMakeRect(239, 141, 130, 24);
    [view addSubview:_centered];
    [view addSubview:_startup];
    _test = [NSButton buttonWithTitle:@"立即测试" target:self action:@selector(test:)];
    _egg = [NSButton buttonWithTitle:@"测试彩蛋视频" target:self action:@selector(test:)];
    _test.frame = NSMakeRect(18, 93, 177, 34);
    _egg.frame = NSMakeRect(195, 93, 177, 34);
    [view addSubview:_test];
    [view addSubview:_egg];
    NSButton *save = [NSButton buttonWithTitle:@"保存并后台潜伏" target:self action:@selector(save:)];
    save.frame = NSMakeRect(18, 54, 354, 34);
    save.keyEquivalent = @"\r";
    [view addSubview:save];
    NSTextField *hint = [NSTextField labelWithString:@"按 Esc 或双击视频可提前关闭。"];
    hint.textColor = NSColor.secondaryLabelColor;
    hint.frame = NSMakeRect(24, 20, 342, 20);
    [view addSubview:hint];
}

- (void)buildMenu {
    _status = [NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
    _status.button.image = [NSImage imageWithSystemSymbolName:@"music.note" accessibilityDescription:@"Pump Up the Jam"];
    if (!_status.button.image) _status.button.title = @"Jam";
    _status.button.toolTip = @"Pump Up the Jam";
    NSMenu *menu = [NSMenu new];
    menu.autoenablesItems = NO;
    _state = [menu addItemWithTitle:@"尚未启动调度" action:NULL keyEquivalent:@""];
    _state.enabled = NO;
    [menu addItem:NSMenuItem.separatorItem];
    [menu addItemWithTitle:@"播放设置…" action:@selector(show:) keyEquivalent:@","].target = self;
    _menuTest = [menu addItemWithTitle:@"立即测试" action:@selector(test:) keyEquivalent:@""];
    _menuEgg = [menu addItemWithTitle:@"测试彩蛋视频" action:@selector(test:) keyEquivalent:@""];
    _menuTest.target = self;
    _menuEgg.target = self;
    [menu addItem:NSMenuItem.separatorItem];
    [menu addItemWithTitle:@"退出 Pump Up the Jam" action:@selector(terminate:) keyEquivalent:@"q"].target = NSApp;
    _status.menu = menu;

    // 无主菜单的菜单栏应用不会自动提供文本编辑快捷键。
    NSMenu *main = [NSMenu new];
    NSMenu *app = [[NSMenu alloc] initWithTitle:@"Pump Up the Jam"];
    [main addItemWithTitle:app.title action:NULL keyEquivalent:@""].submenu = app;
    [app addItemWithTitle:@"退出 Pump Up the Jam" action:@selector(terminate:) keyEquivalent:@"q"];
    NSMenu *edit = [[NSMenu alloc] initWithTitle:@"编辑"];
    [main addItemWithTitle:edit.title action:NULL keyEquivalent:@""].submenu = edit;
    [edit addItemWithTitle:@"剪切" action:@selector(cut:) keyEquivalent:@"x"];
    [edit addItemWithTitle:@"复制" action:@selector(copy:) keyEquivalent:@"c"];
    [edit addItemWithTitle:@"粘贴" action:@selector(paste:) keyEquivalent:@"v"];
    [edit addItemWithTitle:@"全选" action:@selector(selectAll:) keyEquivalent:@"a"];
    NSApp.mainMenu = main;
}

- (BOOL)readConfig:(JamConfig *)out {
    uint32_t *fields[] = {&out->min_minutes, &out->max_minutes, &out->min_seconds,
                          &out->max_seconds, &out->percent};
    NSCharacterSet *invalid = [NSCharacterSet characterSetWithCharactersInString:@"0123456789"].invertedSet;
    for (int i = 0; i < 5; i++) {
        NSString *s = _numbers[i].stringValue;
        if (!s.length || [s rangeOfCharacterFromSet:invalid].location != NSNotFound ||
            s.longLongValue > UINT32_MAX) {
            JamAlert(@"请输入有效的非负整数。");
            [_numbers[i] selectText:nil];
            return NO;
        }
        *fields[i] = (uint32_t)s.longLongValue;
    }
    out->language = (uint32_t)_language.indexOfSelectedItem;
    out->centered = _centered.state == NSControlStateValueOn;
    out->startup = _startup.state == NSControlStateValueOn;
    if (jam_validate(out)) {
        JamAlert(JamError());
        return NO;
    }
    return YES;
}

- (void)schedule {
    [_timer invalidate];
    _timer = nil;
    if (_quitting || _playing) return;
    _test.enabled = _egg.enabled = _menuTest.enabled = _menuEgg.enabled = YES;
    if (!_active) {
        _state.title = @"尚未启动调度";
        return;
    }
    // 单次计时，播放结束后才抽取下一段等待时间。
    _timer = [NSTimer scheduledTimerWithTimeInterval:jam_interval(&_config) target:self
        selector:@selector(fire:) userInfo:nil repeats:NO];
    NSString *date = [NSDateFormatter localizedStringFromDate:_timer.fireDate
        dateStyle:NSDateFormatterShortStyle timeStyle:NSDateFormatterShortStyle];
    _state.title = [@"下次播放：" stringByAppendingString:date];
}

- (void)play:(JamConfig)c forceEgg:(BOOL)force {
    if (_playing || _quitting) return;
    [_timer invalidate];
    _timer = nil;
    _playing = YES;
    _state.title = @"正在播放";
    _test.enabled = _egg.enabled = _menuTest.enabled = _menuEgg.enabled = NO;
    JamPlay(c, force, ^{
        // 播放失败和正常结束共用恢复路径，不假设回调线程。
        dispatch_async(dispatch_get_main_queue(), ^{
            self->_playing = NO;
            [self schedule];
        });
    });
}

- (void)fire:(NSTimer *)timer {
    if (timer == _timer) [self play:_config forceEgg:NO];
}

- (void)test:(id)sender {
    JamConfig c = _config;
    if (_window.visible && ![self readConfig:&c]) return;
    [self play:c forceEgg:sender == _egg || sender == _menuEgg];
}

- (void)save:(id)sender {
    JamConfig c;
    if (![self readConfig:&c]) return;
    if (jam_save(&c)) {
        JamAlert(JamError());
        return;
    }
    // 同步系统实际状态，兼容用户从系统设置手动更改登录项。
    SMAppService *service = SMAppService.mainAppService;
    SMAppServiceStatus status = service.status;
    BOOL registered = status == SMAppServiceStatusEnabled || status == SMAppServiceStatusRequiresApproval;
    NSError *error = nil;
    if (registered != (BOOL)c.startup &&
        !(c.startup ? [service registerAndReturnError:&error] : [service unregisterAndReturnError:&error])) {
        NSString *message = error.localizedDescription ?: @"无法更新登录项，请检查应用安装位置及系统设置。";
        if (jam_save(&_config)) {
            message = [message stringByAppendingFormat:@"\n恢复原配置失败：%@", JamError()];
        }
        JamAlert(message);
        return;
    }
    _config = c;
    _active = YES;
    [_window orderOut:nil];
    [self schedule];
    if (c.startup && service.status == SMAppServiceStatusRequiresApproval) {
        JamAlert(@"请在系统设置的“登录项”中允许 Pump Up the Jam 登录时启动。");
        [SMAppService openSystemSettingsLoginItems];
    }
}

- (void)show:(id)sender {
    if (_quitting) return;
    [NSApp activateIgnoringOtherApps:YES];
    [_window makeKeyAndOrderFront:nil];
}

- (BOOL)applicationShouldHandleReopen:(NSApplication *)app hasVisibleWindows:(BOOL)visible {
    [self show:nil];
    return NO;
}

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    NSString *error = nil;
    if (jam_load(&_config) || jam_validate(&_config)) {
        error = JamError();
        _config = (JamConfig){30, 90, 20, 45, 3, 0, 0, 0};
    }
    [self buildMenu];
    [self buildWindow];
    [NSDistributedNotificationCenter.defaultCenter addObserver:self selector:@selector(show:)
        name:JamShow object:NSUserName() suspensionBehavior:NSNotificationSuspensionBehaviorDeliverImmediately];
    // 主应用登录项不传递 --daemon；再次打开由 reopen 事件显示设置。
    _active = !error && (self.daemon || _config.startup);
    if (_active) [self schedule];
    else [self show:nil];
    if (error) JamAlert(error);
}

- (BOOL)windowShouldClose:(NSWindow *)sender {
    if (_active) [sender orderOut:nil];
    else [NSApp terminate:nil];
    return NO;
}

- (void)applicationWillTerminate:(NSNotification *)notification {
    _quitting = YES;
    [_timer invalidate];
    [NSDistributedNotificationCenter.defaultCenter removeObserver:self];
    [NSStatusBar.systemStatusBar removeStatusItem:_status];
}
@end

int jam_app(int daemon) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        // Finder 通常只发 reopen；直接运行可执行文件则用每用户文件锁互斥。
        // 不删除锁文件，避免新进程锁住不同 inode。进程退出时内核释放锁。
        NSString *path = [NSTemporaryDirectory() stringByAppendingPathComponent:@"PumpUpTheJam.lock"];
        int fd = open(path.fileSystemRepresentation, O_CREAT | O_RDWR | O_CLOEXEC | O_NOFOLLOW, 0600);
        if (fd < 0 || flock(fd, LOCK_EX | LOCK_NB) != 0) {
            BOOL duplicate = fd >= 0 && errno == EWOULDBLOCK;
            if (fd >= 0) close(fd);
            if (!duplicate) {
                JamAlert(@"无法锁定应用实例，请检查临时目录权限。");
                return 1;
            }
            if (!daemon) [NSDistributedNotificationCenter.defaultCenter postNotificationName:JamShow
                object:NSUserName() userInfo:nil deliverImmediately:YES];
            return 0;
        }
        __attribute__((objc_precise_lifetime)) JamApp *delegate = [JamApp new];
        delegate.daemon = daemon != 0;
        NSApp.delegate = delegate;
        [NSApp run];
        close(fd);
        return 0;
    }
}
