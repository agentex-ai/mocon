package ai.agentex.mocon.mobile;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.ColorStateList;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Matrix;
import android.graphics.Typeface;
import android.hardware.Camera;
import android.media.ExifInterface;
import android.os.Bundle;
import android.os.Build;
import android.view.Gravity;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.WindowInsets;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import com.google.zxing.BinaryBitmap;
import com.google.zxing.NotFoundException;
import com.google.zxing.PlanarYUVLuminanceSource;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;

@SuppressWarnings("deprecation")
public final class ScanInvitationActivity extends Activity implements SurfaceHolder.Callback {
    static final String INVITE = "invite";
    static final String PHOTO_REQUEST = "photo_request";
    static final int PHOTO_LIMIT = 1024 * 1024;
    private final QRCodeReader reader = new QRCodeReader();
    private SurfaceHolder surface;
    private Camera camera;
    private boolean visible;
    private String photoRequest;
    private Button shutter;

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        photoRequest = getIntent().getStringExtra(PHOTO_REQUEST);
        if (photoRequest != null && !photoRequest.matches("[a-f0-9]{32}")) {
            finish();
            return;
        }
        showCamera();
        if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{Manifest.permission.CAMERA}, 1);
        }
    }

    private void showCamera() {
        FrameLayout frame = new FrameLayout(this);
        SurfaceView preview = new SurfaceView(this);
        preview.getHolder().addCallback(this);
        frame.addView(preview, new FrameLayout.LayoutParams(-1, -1));
        if (photoRequest != null) {
            shutter = captureButton("Take photo", true);
            shutter.setEnabled(false);
            shutter.setOnClickListener(view -> takePhoto());
            FrameLayout.LayoutParams action = new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM);
            action.setMargins(dp(20), 0, dp(20), dp(12));
            frame.addView(shutter, action);
        } else {
            TextView prompt = new TextView(this);
            prompt.setText("Scan the invitation on your home node");
            prompt.setTextColor(0xffffffff);
            prompt.setTextSize(16);
            prompt.setPadding(dp(20), dp(16), dp(20), dp(16));
            prompt.setBackgroundColor(getColor(R.color.mocon_ink));
            frame.addView(prompt, new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM));
        }
        frame.setBackgroundColor(getColor(R.color.mocon_background));
        captureContent(frame);
    }

    private void captureContent(View view) {
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            view.setOnApplyWindowInsetsListener((content, insets) -> {
                android.graphics.Insets padding = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                content.setPadding(padding.left, padding.top, padding.right, padding.bottom);
                return insets;
            });
        }
        setContentView(view);
        view.requestApplyInsets();
    }

    private Button captureButton(String title, boolean primary) {
        Button view = new Button(this);
        view.setText(title);
        view.setTextSize(16);
        view.setAllCaps(false);
        view.setMinHeight(dp(52));
        if (primary) {
            view.setTextColor(0xffffffff);
            view.setBackgroundTintList(new ColorStateList(new int[][]{{-android.R.attr.state_enabled}, {}},
                new int[]{0xff486259, getColor(R.color.mocon_action)}));
        } else view.setTextColor(getColor(R.color.mocon_action));
        return view;
    }

    @Override public void onResume() {
        super.onResume();
        visible = true;
        startCamera();
    }

    @Override public void onPause() {
        visible = false;
        stopCamera();
        super.onPause();
    }

    @Override public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        if (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) startCamera();
        else finish();
    }

    @Override public void surfaceCreated(SurfaceHolder holder) {
        surface = holder;
        startCamera();
    }

    @Override public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {}

    @Override public void surfaceDestroyed(SurfaceHolder holder) {
        surface = null;
        stopCamera();
    }

    private void startCamera() {
        if (!visible || surface == null || camera != null
            || checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) return;
        try {
            camera = Camera.open();
            camera.setPreviewDisplay(surface);
            camera.setDisplayOrientation(photoRequest == null ? 90 : photoRotation());
            Camera.Parameters settings = camera.getParameters();
            if (settings.getSupportedFocusModes() != null
                && settings.getSupportedFocusModes().contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE)) {
                settings.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE);
            }
            if (photoRequest != null) {
                Camera.Size closest = null;
                for (Camera.Size size : settings.getSupportedPictureSizes()) {
                    int side = Math.max(size.width, size.height);
                    int current = closest == null ? 0 : Math.max(closest.width, closest.height);
                    if (closest == null || (side <= 1920 ? current > 1920 || side > current : current > 1920 && side < current)) {
                        closest = size;
                    }
                }
                if (closest != null) settings.setPictureSize(closest.width, closest.height);
                settings.setJpegQuality(85);
                settings.setRotation(photoRotation());
            }
            camera.setParameters(settings);
            camera.startPreview();
            if (photoRequest == null) camera.setOneShotPreviewCallback(this::decode);
            else shutter.setEnabled(true);
        } catch (Exception error) {
            stopCamera();
            Toast.makeText(this, "Camera unavailable.", Toast.LENGTH_LONG).show();
            finish();
        }
    }

    private int photoRotation() {
        Camera.CameraInfo info = new Camera.CameraInfo();
        Camera.getCameraInfo(0, info);
        int surfaceRotation = getWindowManager().getDefaultDisplay().getRotation();
        int degrees = surfaceRotation == Surface.ROTATION_90 ? 90 : surfaceRotation == Surface.ROTATION_180 ? 180
            : surfaceRotation == Surface.ROTATION_270 ? 270 : 0;
        return (info.orientation - degrees + 360) % 360;
    }

    private void takePhoto() {
        if (!visible || camera == null) return;
        shutter.setEnabled(false);
        try { camera.takePicture(null, null, this::reviewPhoto); }
        catch (RuntimeException error) {
            Toast.makeText(this, "Could not capture a photo.", Toast.LENGTH_LONG).show();
            finish();
        }
    }

    private void reviewPhoto(byte[] jpeg, Camera source) {
        if (!visible || source != camera) return;
        stopCamera();
        try {
            int orientation = new ExifInterface(new ByteArrayInputStream(jpeg)).getAttributeInt(
                ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL);
            int rotation = orientation == ExifInterface.ORIENTATION_ROTATE_90 ? 90
                : orientation == ExifInterface.ORIENTATION_ROTATE_180 ? 180
                : orientation == ExifInterface.ORIENTATION_ROTATE_270 ? 270 : 0;
            Bitmap image = BitmapFactory.decodeByteArray(jpeg, 0, jpeg.length);
            if (image == null) throw new java.io.IOException("Could not read the photo.");
            Matrix transform = new Matrix();
            float scale = Math.min(1f, 1600f / Math.max(image.getWidth(), image.getHeight()));
            transform.postScale(scale, scale);
            transform.postRotate(rotation);
            Bitmap preview = Bitmap.createBitmap(image, 0, 0, image.getWidth(), image.getHeight(), transform, true);
            LinearLayout review = new LinearLayout(this);
            review.setOrientation(LinearLayout.VERTICAL);
            review.setBackgroundColor(getColor(R.color.mocon_background));
            TextView title = new TextView(this);
            title.setText("Review photo");
            title.setTextSize(24);
            title.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
            title.setTextColor(getColor(R.color.mocon_ink));
            title.setPadding(dp(20), dp(12), dp(20), dp(12));
            if (Build.VERSION.SDK_INT >= 28) title.setAccessibilityHeading(true);
            review.addView(title);
            ImageView photo = new ImageView(this);
            photo.setImageBitmap(preview);
            photo.setBackgroundColor(getColor(R.color.mocon_ink));
            photo.setScaleType(ImageView.ScaleType.FIT_CENTER);
            photo.setContentDescription("Photo to send to your home node");
            review.addView(photo, new LinearLayout.LayoutParams(-1, 0, 1));
            LinearLayout actions = new LinearLayout(this);
            actions.setPadding(dp(16), dp(10), dp(16), dp(6));
            Button send = captureButton("Send photo", true);
            send.setOnClickListener(view -> savePhoto(preview));
            Button retake = captureButton("Retake photo", false);
            retake.setOnClickListener(view -> showCamera());
            actions.addView(retake, new LinearLayout.LayoutParams(0, -2, 1));
            LinearLayout.LayoutParams sendSize = new LinearLayout.LayoutParams(0, -2, 1);
            sendSize.leftMargin = dp(8);
            actions.addView(send, sendSize);
            review.addView(actions);
            captureContent(review);
        } catch (Exception error) {
            Toast.makeText(this, "Could not prepare the photo. Try again.", Toast.LENGTH_LONG).show();
            showCamera();
        }
    }

    static File photoFile(Activity activity, String id) {
        return new File(activity.getCacheDir(), "phone-photo-" + id + ".jpg");
    }

    private void savePhoto(Bitmap preview) {
        try {
            ByteArrayOutputStream jpeg = new ByteArrayOutputStream();
            preview.compress(Bitmap.CompressFormat.JPEG, 82, jpeg);
            if (jpeg.size() > PHOTO_LIMIT) {
                jpeg.reset();
                preview.compress(Bitmap.CompressFormat.JPEG, 60, jpeg);
            }
            if (jpeg.size() == 0 || jpeg.size() > PHOTO_LIMIT) throw new java.io.IOException("Photo is too large.");
            File file = photoFile(this, photoRequest);
            try (FileOutputStream output = new FileOutputStream(file)) { jpeg.writeTo(output); }
            setResult(RESULT_OK, new Intent().putExtra(PHOTO_REQUEST, photoRequest));
            finish();
        } catch (Exception error) {
            Toast.makeText(this, "Could not save this photo.", Toast.LENGTH_LONG).show();
        }
    }

    private void decode(byte[] data, Camera source) {
        if (source != camera) return;
        try {
            Camera.Size size = source.getParameters().getPreviewSize();
            PlanarYUVLuminanceSource pixels = new PlanarYUVLuminanceSource(
                data, size.width, size.height, 0, 0, size.width, size.height, false);
            String qr;
            try {
                qr = reader.decode(new BinaryBitmap(new HybridBinarizer(pixels))).getText();
            } catch (NotFoundException error) {
                qr = reader.decode(new BinaryBitmap(new HybridBinarizer(pixels.invert()))).getText();
            }
            EdgeClient.invitation(qr);
            setResult(RESULT_OK, new Intent().putExtra(INVITE, qr));
            finish();
            return;
        } catch (NotFoundException ignored) {
        } catch (Exception ignored) {
            // A non-Mocon QR code in the camera frame is ignored.
        } finally {
            reader.reset();
        }
        source.setOneShotPreviewCallback(this::decode);
    }

    private void stopCamera() {
        if (camera == null) return;
        camera.setPreviewCallback(null);
        camera.stopPreview();
        camera.release();
        camera = null;
    }
}
