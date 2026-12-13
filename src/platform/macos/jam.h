#pragma once
#import <AppKit/AppKit.h>
#include <stdint.h>
#include <stdbool.h>

// 与 Rust Raw 的字段顺序和宽度一致。字符串由 Rust 持有，主线程立即复制。
typedef struct {
    uint32_t min_minutes, max_minutes, min_seconds, max_seconds;
    uint32_t percent, centered, startup, language;
} JamConfig;
int jam_app(int daemon);
int jam_load(JamConfig *out);
int jam_validate(const JamConfig *config);
int jam_save(const JamConfig *config);
uint32_t jam_interval(const JamConfig *config);
const char *jam_error(void);
void JamPlay(JamConfig config, BOOL forceEgg, void (^done)(void));
int jam_begin(const JamConfig *config, bool forceEgg);
const char *jam_path(void);
uint32_t jam_duration(void);
const char *jam_next_quote(void);
uint32_t jam_delay_ms(void);
uint32_t jam_random(uint32_t n);
