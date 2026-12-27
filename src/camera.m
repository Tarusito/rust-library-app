#import <AVFoundation/AVFoundation.h>
#import <Vision/Vision.h>

// Keep only the most recent buffer, even if recognition takes several frames.
@interface BookCamera : NSObject <AVCaptureVideoDataOutputSampleBufferDelegate>
@property(nonatomic, strong) AVCaptureSession *session;
@property(atomic, strong) id latest;
@end

@implementation BookCamera
- (void)captureOutput:(AVCaptureOutput *)output didOutputSampleBuffer:(CMSampleBufferRef)sample
       fromConnection:(AVCaptureConnection *)connection {
    @synchronized(self) { self.latest = (__bridge id)CMSampleBufferGetImageBuffer(sample); }
}
@end

void book_camera_request_permission(void) {
    @autoreleasepool {
        if ([AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeVideo] == AVAuthorizationStatusNotDetermined) {
            dispatch_semaphore_t ready = dispatch_semaphore_create(0);
            [AVCaptureDevice requestAccessForMediaType:AVMediaTypeVideo completionHandler:^(BOOL __unused granted) {
                dispatch_semaphore_signal(ready);
            }];
            dispatch_semaphore_wait(ready, dispatch_time(DISPATCH_TIME_NOW, 60 * NSEC_PER_SEC));
        }
    }
}

// Called on a worker thread. Returning a retained handle gives Rust sole
// ownership of the session until book_camera_close.
void *book_camera_open(int *error) {
    @autoreleasepool {
        *error = 1;
        if ([AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeVideo] != AVAuthorizationStatusAuthorized) return NULL;
        *error = 2;
        AVCaptureDevice *device = [AVCaptureDevice defaultDeviceWithMediaType:AVMediaTypeVideo];
        if (!device) return NULL;
        *error = 3;
        AVCaptureDeviceInput *input = [AVCaptureDeviceInput deviceInputWithDevice:device error:nil];
        BookCamera *camera = [BookCamera new];
        AVCaptureSession *session = [AVCaptureSession new];
        camera.session = session;
        if (!input || ![session canAddInput:input]) return NULL;
        [session addInput:input];
        if ([session canSetSessionPreset:AVCaptureSessionPreset1920x1080])
            session.sessionPreset = AVCaptureSessionPreset1920x1080;
        else if ([session canSetSessionPreset:AVCaptureSessionPreset1280x720])
            session.sessionPreset = AVCaptureSessionPreset1280x720;
        if ([device isFocusModeSupported:AVCaptureFocusModeContinuousAutoFocus] && [device lockForConfiguration:nil]) {
            device.focusMode = AVCaptureFocusModeContinuousAutoFocus;
            [device unlockForConfiguration];
        }
        AVCaptureVideoDataOutput *output = [AVCaptureVideoDataOutput new];
        output.alwaysDiscardsLateVideoFrames = YES;
        output.videoSettings = @{(id)kCVPixelBufferPixelFormatTypeKey: @(kCVPixelFormatType_32BGRA)};
        if (![session canAddOutput:output]) return NULL;
        [session addOutput:output];
        [output setSampleBufferDelegate:camera queue:dispatch_queue_create("book.camera", DISPATCH_QUEUE_SERIAL)];
        [session startRunning];
        if (!session.running) return NULL;
        return (__bridge_retained void *)camera;
    }
}

void book_camera_close(void *handle) {
    @autoreleasepool {
        BookCamera *camera = (__bridge_transfer BookCamera *)handle;
        [camera.session stopRunning];
    }
}

static void recognize(CVPixelBufferRef buffer, uint8_t *code) {
    VNDetectBarcodesRequest *request = [VNDetectBarcodesRequest new];
    request.symbologies = @[VNBarcodeSymbologyEAN13];
    VNImageRequestHandler *handler = [[VNImageRequestHandler alloc] initWithCVPixelBuffer:buffer options:@{}];
    if (![handler performRequests:@[request] error:nil]) return;
    for (VNBarcodeObservation *hit in request.results) {
        NSString *s = hit.payloadStringValue;
        if (([s hasPrefix:@"978"] || [s hasPrefix:@"979"]) && [s lengthOfBytesUsingEncoding:NSUTF8StringEncoding] == 13) {
            memcpy(code, s.UTF8String, 13);
            return;
        }
    }
}

// Output buffers are supplied by the Rust worker. Respect the row padding of
// the actual device and keep full resolution for Vision.
int book_camera_frame(void *handle, uint8_t *rgb, size_t width, size_t height, uint8_t *code,
                      uint8_t *luma, size_t capacity, size_t *dims) {
    @autoreleasepool {
        BookCamera *camera = (__bridge BookCamera *)handle;
        id __attribute__((objc_precise_lifetime)) frame;
        @synchronized(camera) {
            frame = camera.latest;
            camera.latest = nil;
        }
        if (!frame) return 0;
        CVPixelBufferRef buffer = (__bridge CVPixelBufferRef)frame;
        if (CVPixelBufferGetPixelFormatType(buffer) != kCVPixelFormatType_32BGRA ||
            CVPixelBufferLockBaseAddress(buffer, kCVPixelBufferLock_ReadOnly) != kCVReturnSuccess) return -1;
        size_t w = CVPixelBufferGetWidth(buffer), h = CVPixelBufferGetHeight(buffer);
        size_t stride = CVPixelBufferGetBytesPerRow(buffer);
        const uint8_t *base = CVPixelBufferGetBaseAddress(buffer);
        if (!base || !w || !h || w > capacity / h || stride < w * 4) {
            CVPixelBufferUnlockBaseAddress(buffer, kCVPixelBufferLock_ReadOnly);
            return -1;
        }
        dims[0] = w;
        dims[1] = h;
        // Extract luminance at sensor resolution before resizing the preview.
        for (size_t y = 0; y < h; y++) {
            const uint8_t *row = base + y * stride;
            for (size_t x = 0; x < w; x++) {
                const uint8_t *px = row + x * 4;
                luma[y*w+x] = (77*px[2] + 150*px[1] + 29*px[0]) >> 8;
            }
        }
        double scale = MIN((double)width / w, (double)height / h);
        size_t dw = MIN(width, (size_t)(w * scale)), dh = MIN(height, (size_t)(h * scale));
        for (size_t y = 0; y < dh; y++) {
            const uint8_t *row = base + (y * h / dh) * stride;
            uint8_t *dest = rgb + 3 * (((height - dh) / 2 + y) * width + (width - dw) / 2);
            for (size_t x = 0; x < dw; x++) {
                const uint8_t *pixel = row + (x * w / dw) * 4;
                *dest++ = pixel[2];
                *dest++ = pixel[1];
                *dest++ = pixel[0];
            }
        }
        CVPixelBufferUnlockBaseAddress(buffer, kCVPixelBufferLock_ReadOnly);
        recognize(buffer, code);
        return 1;
    }
}
