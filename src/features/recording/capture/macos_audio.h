#import <AVFoundation/AVFoundation.h>

bool MSAuthorizeMicrophone(char *error);

@interface MSRecordingAudio : NSObject
- (int)read:(CMSampleBufferRef)sample samples:(float *)samples capacity:(size_t)capacity
        age:(int64_t *)age error:(char *)error;
@end
