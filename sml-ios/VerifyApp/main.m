#import <UIKit/UIKit.h>
#import <inttypes.h>
#import "sml_kit.h"

static NSString *str(const char *p) { return p ? [NSString stringWithUTF8String:p] ?: @"<invalid UTF-8>" : @"<NULL>"; }
static void record(NSMutableString *out, NSString *name, BOOL ok, NSString *actual) {
    NSString *line = [NSString stringWithFormat:@"%@ %@ | %@", ok ? @"PASS" : @"FAIL", name, actual];
    [out appendFormat:@"%@\n", line]; NSLog(@"[SMLVerify] %@", line);
}
static NSString *runChecks(void) {
    NSMutableString *out = [NSMutableString stringWithString:@"SML ObjC bridge verification\n\n"];
    const char *version = sml_objc_bridge_version();
    record(out, @"bridge_version", version && version[0], [NSString stringWithFormat:@"version=%@", str(version)]);
    LunarC lunar = {0}; int32_t rc = sml_objc_lunar_from_gregorian(2023,3,22,&lunar);
    record(out, @"lunar_from_gregorian", rc == 0 && lunar.year == 2023 && lunar.month == 2 && lunar.day == 1 && lunar.is_leap_month, [NSString stringWithFormat:@"rc=%d lunar=%d-%u-%u leap=%d",rc,lunar.year,lunar.month,lunar.day,lunar.is_leap_month]);
    LunarC input = {2023,2,1,true}; YmdC date = {0}; rc = sml_objc_lunar_to_gregorian(&input,&date);
    record(out, @"lunar_to_gregorian", rc == 0 && date.year == 2023 && date.month == 3 && date.day == 22, [NSString stringWithFormat:@"rc=%d date=%d-%u-%u",rc,date.year,date.month,date.day]);
    uint64_t h = sml_objc_rrule_parse("FREQ=DAILY;COUNT=3");
    record(out, @"rrule_parse", h >= 8, [NSString stringWithFormat:@"handle=%" PRIu64,h]);
    int64_t values[3] = {0}; size_t n = 0; rc = sml_objc_rrule_expand(h,0,259200000,values,3,&n);
    record(out, @"rrule_expand", rc == 0 && n == 3 && values[0] == 0 && values[1] == 86400000 && values[2] == 172800000, [NSString stringWithFormat:@"rc=%d count=%zu values=[%" PRId64 @",%" PRId64 @",%" PRId64 @"]",rc,n,values[0],values[1],values[2]]);
    rc = sml_objc_rrule_free(h); record(out, @"rrule_free", rc == 0, [NSString stringWithFormat:@"rc=%d",rc]);
    WeatherInfoC info = {0}; rc = sml_objc_weather_info(61,&info);
    record(out, @"weather_info", rc == 0 && [str(info.icon) isEqualToString:@"rain-light"] && [str(info.name_zh) isEqualToString:@"小雨"] && [str(info.name_en) isEqualToString:@"Light rain"], [NSString stringWithFormat:@"rc=%d icon=%@ zh=%@ en=%@",rc,str(info.icon),str(info.name_zh),str(info.name_en)]);
    NSString *s = str(sml_objc_ios_weather_icon("00")); record(out,@"ios_weather_icon",[s isEqualToString:@"Sunny"],[NSString stringWithFormat:@"00 → %@",s]);
    s = str(sml_objc_ios_wind_speed_en("0")); record(out,@"ios_wind_speed_en",[s isEqualToString:@"<10m/h"],[NSString stringWithFormat:@"0 → %@",s]);
    s = str(sml_objc_ios_wind_speed_zh("0")); record(out,@"ios_wind_speed_zh",[s isEqualToString:@"微风"],[NSString stringWithFormat:@"0 → %@",s]);
    s = str(sml_objc_ios_wind_direction("2")); record(out,@"ios_wind_direction",[s isEqualToString:@"East"],[NSString stringWithFormat:@"2 → %@",s]);
    return out;
}
@interface AppDelegate : UIResponder <UIApplicationDelegate>
@property(nonatomic,strong) UIWindow *window;
@end
@implementation AppDelegate
- (BOOL)application:(UIApplication *)application didFinishLaunchingWithOptions:(NSDictionary *)options {
    self.window = [[UIWindow alloc] initWithFrame:UIScreen.mainScreen.bounds];
    UIViewController *vc = [UIViewController new]; vc.view.backgroundColor = UIColor.systemBackgroundColor;
    UITextView *view = [[UITextView alloc] initWithFrame:vc.view.bounds]; view.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight; view.editable = NO; view.font = [UIFont monospacedSystemFontOfSize:14 weight:UIFontWeightRegular]; view.textContainerInset = UIEdgeInsetsMake(55,12,30,12);
    [vc.view addSubview:view]; self.window.rootViewController = vc; [self.window makeKeyAndVisible];
    NSString *results = runChecks();
    NSString *path = [NSSearchPathForDirectoriesInDomains(NSDocumentDirectory, NSUserDomainMask, YES).firstObject stringByAppendingPathComponent:@"verify-results.txt"];
    NSError *error = nil; BOOL saved = [results writeToFile:path atomically:YES encoding:NSUTF8StringEncoding error:&error];
    NSString *status = saved ? [NSString stringWithFormat:@"Saved: %@",path] : [NSString stringWithFormat:@"SAVE FAILED: %@",error]; NSLog(@"[SMLVerify] %@",status);
    view.text = [results stringByAppendingFormat:@"\n%@\n",status];
    return YES;
}
@end
int main(int argc, char *argv[]) { @autoreleasepool { return UIApplicationMain(argc,argv,nil,NSStringFromClass(AppDelegate.class)); } }
