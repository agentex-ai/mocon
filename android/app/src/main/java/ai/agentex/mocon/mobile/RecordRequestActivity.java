package ai.agentex.mocon.mobile;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaPlayer;
import android.media.MediaRecorder;
import android.os.Bundle;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;

public final class RecordRequestActivity extends Activity {
    static final String REQUEST = "recording_request";
    private static final int RATE = 16_000;
    private static final int PCM_LIMIT = 15 * RATE * 2;
    static final int WAVE_LIMIT = PCM_LIMIT + 44;

    private static final class Capture {
        volatile boolean stop;
    }

    private String request;
    private LinearLayout panel;
    private TextView status;
    private Capture capture;
    private File draft;
    private MediaPlayer player;
    private boolean visible;

    static File recordingFile(Context context, String request) {
        if (!request.matches("[a-f0-9]{32}")) throw new IllegalArgumentException("Invalid recording request ID.");
        return new File(context.getCacheDir(), "phone-recording-" + request + ".wav");
    }

    @Override public void onCreate(Bundle saved) {
        super.onCreate(saved);
        request = getIntent().getStringExtra(REQUEST);
        if (request == null || !request.matches("[a-f0-9]{32}")) {
            finish();
            return;
        }
        setTitle("Record for Mocon");
        panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        int padding = Math.round(24 * getResources().getDisplayMetrics().density);
        panel.setPadding(padding, padding, padding, padding);
        setContentView(panel);
        idle("Record up to 15 seconds. Listen before sending to your home node.");
    }

    @Override protected void onStart() {
        super.onStart();
        visible = true;
    }

    @Override protected void onPause() {
        if (capture != null) {
            capture.stop = true;
            capture = null;
            if (!isFinishing()) idle("Recording discarded. You can record again.");
        }
        super.onPause();
    }

    @Override protected void onStop() {
        visible = false;
        stopPlayback();
        if (draft != null) {
            draft.delete();
            draft = null;
        }
        if (panel != null && !isFinishing()) idle("Recording discarded. You can record again.");
        super.onStop();
    }

    @Override public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(code, permissions, results);
        if (code != 1 || results.length == 0) return;
        if (results[0] == PackageManager.PERMISSION_GRANTED && visible) startCapture();
        else idle("Microphone permission is required to record.");
    }

    private void controls(String description) {
        panel.removeAllViews();
        status = new TextView(this);
        status.setText(description);
        status.setTextSize(17);
        panel.addView(status);
    }

    private void button(String label, Runnable action) {
        Button view = new Button(this);
        view.setText(label);
        view.setOnClickListener(v -> action.run());
        panel.addView(view);
    }

    private void idle(String description) {
        controls(description);
        button("Start recording", () -> {
            if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) startCapture();
            else requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, 1);
        });
        button("Cancel", this::finish);
    }

    private void startCapture() {
        if (!visible || capture != null) return;
        Capture current = new Capture();
        capture = current;
        controls("Recording. This clip is kept on your phone until you send it.");
        button("Stop recording", () -> current.stop = true);
        button("Cancel", this::finish);
        new Thread(() -> capture(current), "mocon-recorder").start();
    }

    private void capture(Capture current) {
        try {
            int size = AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT);
            if (size <= 0) throw new IOException("The microphone does not support this recording format.");
            AudioRecord recorder = new AudioRecord(MediaRecorder.AudioSource.MIC, RATE,
                AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, Math.max(size, 4096));
            ByteArrayOutputStream pcm = new ByteArrayOutputStream();
            try {
                if (recorder.getState() != AudioRecord.STATE_INITIALIZED) throw new IOException("Microphone unavailable.");
                if (current.stop) return;
                recorder.startRecording();
                byte[] buffer = new byte[2048];
                while (!current.stop && pcm.size() < PCM_LIMIT) {
                    int count = recorder.read(buffer, 0, Math.min(buffer.length, PCM_LIMIT - pcm.size()));
                    if (count <= 0 || count % 2 != 0) throw new IOException("Recording was interrupted.");
                    pcm.write(buffer, 0, count);
                }
            } finally {
                try {
                    if (recorder.getRecordingState() == AudioRecord.RECORDSTATE_RECORDING) recorder.stop();
                } finally {
                    recorder.release();
                }
            }
            runOnUiThread(() -> {
                if (visible && capture == current) {
                    capture = null;
                    review(pcm.toByteArray());
                }
            });
        } catch (Exception error) {
            runOnUiThread(() -> {
                if (visible && capture == current) {
                    capture = null;
                    idle("Could not record from this microphone.");
                }
            });
        }
    }

    private void review(byte[] pcm) {
        if (pcm.length == 0) {
            idle("The recording was empty. Try again.");
            return;
        }
        try {
            draft = File.createTempFile("phone-recording-draft-", ".wav", getCacheDir());
            try (FileOutputStream output = new FileOutputStream(draft)) {
                ByteBuffer header = ByteBuffer.allocate(44).order(ByteOrder.LITTLE_ENDIAN);
                header.put("RIFF".getBytes(StandardCharsets.US_ASCII)).putInt(pcm.length + 36);
                header.put("WAVEfmt ".getBytes(StandardCharsets.US_ASCII)).putInt(16);
                header.putShort((short) 1).putShort((short) 1).putInt(RATE).putInt(RATE * 2);
                header.putShort((short) 2).putShort((short) 16);
                header.put("data".getBytes(StandardCharsets.US_ASCII)).putInt(pcm.length);
                output.write(header.array());
                output.write(pcm);
            }
        } catch (IOException error) {
            if (draft != null) draft.delete();
            draft = null;
            idle("Could not save this recording.");
            return;
        }
        controls(String.format(java.util.Locale.US, "%.1f seconds. Your home node will transcribe it locally.", pcm.length / (RATE * 2.0)));
        button("Play recording", this::play);
        button("Send recording", () -> {
            stopPlayback();
            if (draft != null && draft.renameTo(recordingFile(this, request))) {
                draft = null;
                setResult(RESULT_OK, new Intent().putExtra(REQUEST, request));
                finish();
            } else status.setText("Could not prepare the recording for sending.");
        });
        button("Record again", () -> {
            stopPlayback();
            if (draft != null) draft.delete();
            draft = null;
            startCapture();
        });
        button("Cancel", this::finish);
    }

    private void play() {
        stopPlayback();
        if (draft == null) return;
        player = new MediaPlayer();
        try {
            player.setDataSource(draft.getAbsolutePath());
            player.setOnPreparedListener(loaded -> {
                if (visible && player == loaded) loaded.start();
            });
            player.setOnCompletionListener(loaded -> stopPlayback());
            player.setOnErrorListener((loaded, what, extra) -> {
                stopPlayback();
                status.setText("Could not play this recording.");
                return true;
            });
            player.prepareAsync();
        } catch (IOException | IllegalStateException error) {
            stopPlayback();
            status.setText("Could not play this recording.");
        }
    }

    private void stopPlayback() {
        if (player != null) {
            player.release();
            player = null;
        }
    }
}
