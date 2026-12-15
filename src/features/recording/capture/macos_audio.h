#import <AVFoundation/AVFoundation.h>

bool MSAuthorizeMicrophone(char *error);

@interface MSRecordingAudio : NSObject
@property(nonatomic, readonly) NSMutableArray *pending;
- (int)read:(CMSampleBufferRef)sample samples:(float *)samples capacity:(size_t)capacity
        pts:(int64_t *)pts error:(char *)error;
@end
