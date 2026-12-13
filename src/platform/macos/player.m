#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <QuartzCore/QuartzCore.h>
#include <float.h>
#include <math.h>
#import "jam.h"

// 与 Windows 版一样，按鼠标所在屏幕的可用区域计算 4:3 窗口。
static NSRect JamFrame(BOOL centered) {
    NSScreen *screen = NSScreen.mainScreen;
    NSPoint mouse = NSEvent.mouseLocation;
    for (NSScreen *candidate in NSScreen.screens) {
        if (NSPointInRect(mouse, candidate.frame)) {
            screen = candidate;
            break;
        }
    }
    NSRect area = screen.visibleFrame;
    CGFloat unit = floor(MIN(NSWidth(area) * 0.45, NSHeight(area)) / 4);
    CGFloat w = unit * 4, h = unit * 3, inset = floor(unit / 12);
    uint32_t corner = centered ? 0 : jam_random(5);
    CGFloat x = NSMidX(area) - w / 2, y = NSMidY(area) - h / 2;
    if (corner) {
        x = corner % 2 ? NSMinX(area) + inset : NSMaxX(area) - inset - w;
        // AppKit 的屏幕坐标从左下角起算。
        y = corner >= 3 ? NSMinY(area) + inset : NSMaxY(area) - inset - h;
    }
    return NSMakeRect(floor(x), floor(y), w, h);
}

static NSString *JamString(const char *text) {
    return text ? [NSString stringWithUTF8String:text] : nil;
}

static void JamComplete(NSString *error, void (^done)(void)) {
    if (error) {
        NSAlert *alert = [NSAlert new];
        alert.alertStyle = NSAlertStyleCritical;
        alert.messageText = @"Pump Up the Jam 播放失败";
        alert.informativeText = error;
        [alert runModal];
    }
    if (done) done();
}

// 字幕作为独立子视图叠在视频之上，不对视频帧做二次绘制。
@interface JamCaption : NSView
@property(nonatomic, copy) NSString *text;
@end

@implementation JamCaption
- (void)drawRect:(NSRect)dirtyRect {
    if (!self.text.length) return;
    [[NSColor colorWithWhite:0 alpha:205.0 / 255] setFill];
    NSRectFill(self.bounds);
    CGFloat width = NSWidth(self.bounds);
    NSRect rect = NSInsetRect(self.bounds, width / 30, 0);
    NSMutableParagraphStyle *style = [NSMutableParagraphStyle new];
    style.alignment = NSTextAlignmentCenter;
    NSDictionary *attributes = @{
        NSFontAttributeName: [NSFont systemFontOfSize:MAX(12, floor(width / 36)) weight:NSFontWeightMedium],
        NSForegroundColorAttributeName: NSColor.whiteColor,
        NSParagraphStyleAttributeName: style
    };
    NSStringDrawingOptions options = NSStringDrawingUsesLineFragmentOrigin | NSStringDrawingTruncatesLastVisibleLine;
    NSRect measured = [self.text boundingRectWithSize:rect.size options:options attributes:attributes context:nil];
    rect = NSInsetRect(rect, 0, MAX(0, floor((NSHeight(rect) - NSHeight(measured)) / 2)));
    [self.text drawWithRect:rect options:options attributes:attributes context:nil];
}
@end

@interface JamPanel : NSPanel {
    AVQueuePlayer *_player;
    AVPlayerLooper *_looper;
    AVPlayerLayer *_video;
    JamCaption *_caption;
    NSTimer *_timer;
    NSTimeInterval _opened, _started, _duration, _nextQuote;
    void (^_done)(void);
    BOOL _finished;
}
- (void)startURL:(NSURL *)url done:(void (^)(void))done;
@end

@implementation JamPanel
- (BOOL)canBecomeKeyWindow { return YES; }

- (void)sendEvent:(NSEvent *)event {
    if ((event.type == NSEventTypeKeyDown && event.keyCode == 53) ||
        (event.type == NSEventTypeLeftMouseDown && event.clickCount == 2)) {
        [self close];
        return;
    }
    [super sendEvent:event];
}

- (void)finish:(NSString *)error {
    if (_finished) return;
    _finished = YES;
    [_timer invalidate];
    _timer = nil;
    [_player pause];
    [_looper disableLooping];
    _looper = nil;
    _video.player = nil;
    [_video removeFromSuperlayer];
    _video = nil;
    [_player removeAllItems];
    _player = nil;
    void (^done)(void) = _done;
    _done = nil;
    [super close];
    JamComplete(error, done);
}

- (void)close { [self finish:nil]; }

- (void)updateQuote:(NSTimeInterval)elapsed {
    // Rust 返回的指针只借用一次，先复制再读取该条字幕的停留时间。
    _caption.text = JamString(jam_next_quote());
    uint32_t delay = jam_delay_ms();
    _nextQuote = _caption.text.length ? elapsed + delay / 1000.0 : DBL_MAX;
    _caption.needsDisplay = YES;
}

- (void)tick:(NSTimer *)timer {
    AVPlayerItem *item = _player.currentItem;
    if (_player.status == AVPlayerStatusFailed || item.status == AVPlayerItemStatusFailed ||
        _looper.status == AVPlayerLooperStatusFailed) {
        NSError *error = item.error ?: _player.error ?: _looper.error;
        [self finish:error.localizedDescription ?: @"无法解码视频。"];
        return;
    }
    NSTimeInterval now = NSProcessInfo.processInfo.systemUptime;
    if (!_started) {
        if (_player.timeControlStatus == AVPlayerTimeControlStatusPlaying) {
            _started = now;
        } else {
            if (now - _opened >= 10) [self finish:@"视频启动超时。"];
            return;
        }
    }
    // 按首次真正开始播放后的时间计时，循环换片不重置倒计时。
    NSTimeInterval elapsed = now - _started;
    if (elapsed >= _duration) [self close];
    else if (elapsed >= _nextQuote) [self updateQuote:elapsed];
}

- (void)startURL:(NSURL *)url done:(void (^)(void))done {
    _done = [done copy];
    uint32_t seconds = jam_duration();
    _duration = MAX(20u, seconds);
    self.releasedWhenClosed = NO;
    self.hidesOnDeactivate = NO;
    self.level = NSFloatingWindowLevel;
    self.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces | NSWindowCollectionBehaviorFullScreenAuxiliary;
    self.backgroundColor = NSColor.blackColor;
    self.title = @"Pump Up the Jam";
    NSView *view = self.contentView;
    view.wantsLayer = YES;
    _player = [AVQueuePlayer queuePlayerWithItems:@[]];
    _player.muted = NO;
    _player.volume = 1;
    _looper = [AVPlayerLooper playerLooperWithPlayer:_player templateItem:[AVPlayerItem playerItemWithURL:url]];
    _video = [AVPlayerLayer playerLayerWithPlayer:_player];
    _video.videoGravity = AVLayerVideoGravityResizeAspect;
    _video.frame = view.bounds;
    [view.layer addSublayer:_video];
    _caption = [[JamCaption alloc] initWithFrame:NSMakeRect(0, 0, NSWidth(view.bounds), NSHeight(view.bounds) / 4)];
    _caption.wantsLayer = YES;
    [view addSubview:_caption];
    [self updateQuote:0];
    _opened = NSProcessInfo.processInfo.systemUptime;
    // 运行循环通过定时器持有窗口，所有关闭路径统一在 finish 中解除引用。
    _timer = [NSTimer timerWithTimeInterval:0.06 target:self selector:@selector(tick:) userInfo:nil repeats:YES];
    [NSRunLoop.mainRunLoop addTimer:_timer forMode:NSRunLoopCommonModes];
    [self makeKeyAndOrderFront:nil];
    [_player play];
}
@end

void JamPlay(JamConfig config, BOOL egg, void (^done)(void)) {
    if (!NSThread.isMainThread) {
        dispatch_async(dispatch_get_main_queue(), ^{ JamPlay(config, egg, done); });
        return;
    }
    if (jam_begin(&config, egg) != 0) {
        JamComplete(JamString(jam_error()) ?: @"无法准备视频。", done);
        return;
    }
    NSString *path = JamString(jam_path());
    if (!path.length || ![NSFileManager.defaultManager isReadableFileAtPath:path]) {
        JamComplete(@"视频文件不存在或无法读取。", done);
        return;
    }
    NSRect frame = JamFrame(config.centered != 0);
    JamPanel *panel = NSIsEmptyRect(frame) ? nil : [[JamPanel alloc]
        initWithContentRect:frame styleMask:NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel
        backing:NSBackingStoreBuffered defer:NO];
    if (!panel) {
        JamComplete(@"无法创建播放窗口。", done);
        return;
    }
    [panel startURL:[NSURL fileURLWithPath:path] done:done];
}
