#import "AppDelegate.h"

#import <React/RCTBundleURLProvider.h>
#import <ReactAppDependencyProvider/RCTAppDependencyProvider.h>

@implementation AppDelegate

- (void)applicationDidFinishLaunching:(NSNotification *)notification
{
  self.moduleName = @"MonitorRN";
  // You can add your custom initial props in the dictionary below.
  // They will be passed down to the ViewController used by React Native.
  self.initialProps = @{};
  self.dependencyProvider = [RCTAppDependencyProvider new];
  
  [super applicationDidFinishLaunching:notification];
  self.window.styleMask |= NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable;
  [self.window setTitle:self.moduleName];
  [self installMonitorMenu];
  [self.window setFrame:NSMakeRect(80, 120, 1000, 680) display:YES];
  [NSApp activateIgnoringOtherApps:YES];
  [self.window makeKeyAndOrderFront:nil];
}

- (void)installMonitorMenu
{
  NSMenu *mainMenu = [NSApp mainMenu];
  if (mainMenu == nil) {
    mainMenu = [[NSMenu alloc] init];
    [NSApp setMainMenu:mainMenu];
  }
  NSMenuItem *monitorItem = [[NSMenuItem alloc] initWithTitle:@"Monitor" action:nil keyEquivalent:@""];
  NSMenu *monitorMenu = [[NSMenu alloc] initWithTitle:@"Monitor"];
  [monitorMenu addItemWithTitle:@"Search" action:@selector(search:) keyEquivalent:@"f"];
  NSMenuItem *pause = [monitorMenu addItemWithTitle:@"Pause" action:@selector(togglePause:) keyEquivalent:@" "];
  pause.keyEquivalentModifierMask = 0;
  [monitorMenu addItemWithTitle:@"Processes" action:@selector(showProcesses:) keyEquivalent:@"1"];
  [monitorMenu addItemWithTitle:@"Apps" action:@selector(showApps:) keyEquivalent:@"2"];
  [monitorMenu addItemWithTitle:@"Close Details" action:@selector(dismissDetails:) keyEquivalent:@"\033"];
  [[monitorMenu itemWithTitle:@"Close Details"] setKeyEquivalentModifierMask:0];
  monitorItem.submenu = monitorMenu;
  [mainMenu addItem:monitorItem];
}

- (void)search:(id)sender { [self emitCommand:@"search"]; }
- (void)togglePause:(id)sender { [self emitCommand:@"pause"]; }
- (void)showProcesses:(id)sender { [self emitCommand:@"processes"]; }
- (void)showApps:(id)sender { [self emitCommand:@"apps"]; }
- (void)dismissDetails:(id)sender { [self emitCommand:@"dismiss"]; }

- (void)emitCommand:(NSString *)command
{
  [self.bridge enqueueJSCall:@"RCTDeviceEventEmitter" method:@"emit" args:@[@"monitor-command", command] completion:nil];
}

- (NSURL *)sourceURLForBridge:(RCTBridge *)bridge
{
  return [self bundleURL];
}

- (NSURL *)bundleURL
{
#if DEBUG
  return [[RCTBundleURLProvider sharedSettings] jsBundleURLForBundleRoot:@"index"];
#else
  return [[NSBundle mainBundle] URLForResource:@"main" withExtension:@"jsbundle"];
#endif
}

/// This method controls whether the `concurrentRoot`feature of React18 is turned on or off.
///
/// @see: https://reactjs.org/blog/2022/03/29/react-v18.html
/// @note: This requires to be rendering on Fabric (i.e. on the New Architecture).
/// @return: `true` if the `concurrentRoot` feature is enabled. Otherwise, it returns `false`.
- (BOOL)concurrentRootEnabled
{
#ifdef RN_FABRIC_ENABLED
  return true;
#else
  return false;
#endif
}

@end
