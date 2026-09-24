#import <React/RCTBridgeModule.h>

@interface RCT_EXTERN_MODULE(CollectorModule, NSObject)

RCT_EXTERN_METHOD(sample:(RCTPromiseResolveBlock)resolve
                  reject:(RCTPromiseRejectBlock)reject)

@end
