package ai.agentex.mocon.mobile;

import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.os.Handler;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import android.speech.tts.Voice;
import android.widget.ImageButton;

import java.net.URI;
import java.util.Comparator;
import java.util.Locale;
import java.util.Set;
import java.util.UUID;
import java.util.function.Consumer;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

final class ReplySpeech {
    private static final AudioAttributes AUDIO = new AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
        .build();

    private final Context context;
    private final AudioManager audio;
    private final Handler main;
    private final Consumer<String> failure;
    private TextToSpeech engine;
    private boolean ready;
    private int engineGeneration;
    private int playbackGeneration;
    private AudioFocusRequest focus;
    private ImageButton button;
    private String text = "";
    private String part;
    private int offset;

    ReplySpeech(Context context, Handler main, Consumer<String> failure) {
        this.context = context;
        audio = context.getSystemService(AudioManager.class);
        this.main = main;
        this.failure = failure;
    }

    void toggle(ImageButton control, String reply) {
        boolean stopping = button == control;
        stop();
        if (stopping || reply.trim().isEmpty()) return;
        button = control;
        Locale locale = replyLocale(reply, Locale.getDefault());
        text = preprocessForSpeech(reply, locale);
        if (text.isEmpty()) {
            stop();
            return;
        }
        updateButton(control, "Cancel loading speech", R.drawable.ic_speech_stop);
        if (engine == null) {
            int generation = ++engineGeneration;
            engine = new TextToSpeech(context, status -> main.post(() -> initialized(generation, status)));
        } else if (ready) {
            start();
        }
    }

    void playWhenIdle(ImageButton control, String reply) {
        if (button == null) toggle(control, reply);
    }

    private void initialized(int generation, int status) {
        if (generation != engineGeneration) return;
        if (status != TextToSpeech.SUCCESS) {
            if (button != null) fail("System speech is unavailable.");
            close();
            return;
        }
        ready = true;
        engine.setAudioAttributes(AUDIO);
        engine.setOnUtteranceProgressListener(new UtteranceProgressListener() {
            @Override public void onStart(String id) {
                main.post(() -> {
                    if (id.equals(part)) updateButton(button, "Stop reading", R.drawable.ic_speech_stop);
                });
            }

            @Override public void onDone(String id) {
                main.post(() -> { if (id.equals(part)) speakNext(); });
            }

            @Override public void onError(String id) {
                main.post(() -> { if (id.equals(part)) fail("Could not read this reply aloud."); });
            }

            @Override public void onStop(String id, boolean interrupted) {
                main.post(() -> { if (id.equals(part)) stop(); });
            }
        });
        if (button != null) start();
    }

    private void start() {
        Locale locale = replyLocale(text, Locale.getDefault());
        Voice voice = localVoice(locale);
        if (voice == null || engine.setVoice(voice) != TextToSpeech.SUCCESS) {
            fail("Install an offline speech voice for " + locale.getDisplayLanguage() + " in system settings.");
            return;
        }
        int generation = ++playbackGeneration;
        AudioFocusRequest request = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
            .setAudioAttributes(AUDIO)
            .setWillPauseWhenDucked(true)
            .setOnAudioFocusChangeListener(change -> {
                if (change < 0 && generation == playbackGeneration) stop();
            }, main)
            .build();
        if (audio == null || audio.requestAudioFocus(request) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            fail("Audio is busy. Try reading the reply again.");
            return;
        }
        focus = request;
        speakNext();
    }

    private Voice localVoice(Locale locale) {
        Voice preferred = engine.getDefaultVoice();
        if (available(preferred, locale) && preferred.getLocale().equals(locale)) return preferred;
        Set<Voice> voices = engine.getVoices();
        if (voices == null) return null;
        return voices.stream()
            .filter(voice -> available(voice, locale))
            .max(Comparator.comparing((Voice voice) -> voice.getLocale().equals(locale))
                .thenComparing(voice -> voice.equals(preferred))
                .thenComparingInt(Voice::getQuality))
            .orElse(null);
    }

    private static boolean available(Voice voice, Locale locale) {
        if (voice == null || voice.isNetworkConnectionRequired()
            || !voice.getLocale().getLanguage().equals(locale.getLanguage())) return false;
        Set<String> features = voice.getFeatures();
        return features == null || !features.contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED);
    }

    private void speakNext() {
        while (offset < text.length() && Character.isWhitespace(text.charAt(offset))) offset++;
        if (offset == text.length()) {
            stop();
            return;
        }
        int end = chunkEnd(text, offset, TextToSpeech.getMaxSpeechInputLength());
        String chunk = text.substring(offset, end);
        offset = end;
        part = UUID.randomUUID().toString();
        if (engine.speak(chunk, TextToSpeech.QUEUE_ADD, null, part) != TextToSpeech.SUCCESS) {
            fail("Could not read this reply aloud.");
        }
    }

    static int chunkEnd(String text, int start, int limit) {
        int end = start + Math.min(limit, text.length() - start);
        if (end == text.length()) return end;
        if (Character.isHighSurrogate(text.charAt(end - 1))) end--;
        for (int split = end; split > start + (end - start) / 2; split--) {
            if (Character.isWhitespace(text.charAt(split - 1))) return split;
        }
        return end;
    }

    private static Locale replyLocale(String text, Locale system) {
        // ponytail: sample the first 1,024 UTF-16 units for CJK script. Use the system
        // language for other replies; a local language identifier can handle mixed-language text.
        int han = 0;
        int latin = 0;
        for (int i = 0; i < Math.min(text.length(), 1024); ) {
            int character = text.codePointAt(i);
            i += Character.charCount(character);
            switch (Character.UnicodeScript.of(character)) {
                case HIRAGANA:
                case KATAKANA:
                    return Locale.JAPANESE;
                case HANGUL:
                    return Locale.KOREAN;
                case HAN:
                    han++;
                    break;
                case LATIN:
                    latin++;
                    break;
                default:
                    break;
            }
        }
        return han > latin && !system.getLanguage().equals("zh") ? Locale.SIMPLIFIED_CHINESE : system;
    }

    private static final Pattern RE_MERMAID_BLOCK = Pattern.compile("```mermaid[\\s\\S]*?```", Pattern.CASE_INSENSITIVE);
    private static final Pattern RE_CODE_BLOCK = Pattern.compile("```([a-zA-Z0-9_+-]+)?\\s*\\n?[\\s\\S]*?```");
    private static final Pattern RE_INLINE_CODE = Pattern.compile("`([^`]+)`");
    private static final Pattern RE_TABLE_BLOCK = Pattern.compile("(?m)^\\|[^\\n]*\\|(?:\\r?\\n\\|[^\\n]*\\|)+");
    private static final Pattern RE_MD_IMAGE = Pattern.compile("!\\[([^\\]]*)\\]\\([^)]+\\)");
    private static final Pattern RE_URL = Pattern.compile("https?://[^\\s<>)\"']+");
    private static final Pattern RE_MD_LINK = Pattern.compile("\\[([^\\]]+)\\]\\([^)]+\\)");
    private static final Pattern RE_TYPELESS_MARKER = Pattern.compile("\\[\\[TYPELESS_CARD:[^\\]]+\\]\\]");
    private static final Pattern RE_HTML_TAG = Pattern.compile("<[^>]+>");
    private static final Pattern RE_HEADING = Pattern.compile("(?m)^#{1,6}\\s+");
    private static final Pattern RE_BLOCKQUOTE = Pattern.compile("(?m)^>\\s?(?:\\[!(?:NOTE|TIP|WARNING|IMPORTANT|CAUTION)\\]\\s*)?");
    private static final Pattern RE_HR = Pattern.compile("(?m)^[-*_]{3,}\\s*$");
    private static final Pattern RE_BOLD_STAR = Pattern.compile("\\*\\*([^*\\r\\n]+)\\*\\*");
    private static final Pattern RE_ITALIC_STAR = Pattern.compile("\\*([^*\\r\\n]+)\\*");
    private static final Pattern RE_BOLD_UNDER = Pattern.compile("__([^_\\r\\n]+)__");
    private static final Pattern RE_ITALIC_UNDER = Pattern.compile("_([^_\\r\\n]+)_");
    private static final Pattern RE_STRIKE = Pattern.compile("~~([^~\\r\\n]+)~~");
    private static final Pattern RE_UL_MARKER = Pattern.compile("(?m)^\\s*[-*+•]\\s+(?:\\[[ xX]\\]\\s+)?");
    private static final Pattern RE_OL_MARKER = Pattern.compile("(?m)^\\s*\\d+\\.\\s+");
    private static final Pattern RE_STRAY_SYMBOLS = Pattern.compile("[#*`~|\\\\]+");

    /**
     * Cleans Markdown, code blocks, URLs, and unspoken symbols before TTS synthesis
     * (ported from ZimaOS-Blue voice.ts preprocessForSpeech).
     */
    static String preprocessForSpeech(String raw, Locale locale) {
        if (raw == null) return "";
        String text = raw;
        boolean zh = locale != null && "zh".equals(locale.getLanguage());

        text = RE_MERMAID_BLOCK.matcher(text).replaceAll(zh ? "流程图。" : "Diagram.");

        Matcher codeMatcher = RE_CODE_BLOCK.matcher(text);
        StringBuffer codeBuf = new StringBuffer();
        while (codeMatcher.find()) {
            String lang = codeMatcher.group(1);
            String replacement = (lang != null && !lang.trim().isEmpty())
                ? (zh ? lang.trim() + "代码块。" : lang.trim() + " code block.")
                : (zh ? "代码块。" : "Code block.");
            codeMatcher.appendReplacement(codeBuf, Matcher.quoteReplacement(replacement));
        }
        codeMatcher.appendTail(codeBuf);
        text = codeBuf.toString();

        Matcher inlineMatcher = RE_INLINE_CODE.matcher(text);
        StringBuffer inlineBuf = new StringBuffer();
        while (inlineMatcher.find()) {
            String code = inlineMatcher.group(1);
            String replacement = code.length() > 15 ? (zh ? "代码" : "code") : code;
            inlineMatcher.appendReplacement(inlineBuf, Matcher.quoteReplacement(replacement));
        }
        inlineMatcher.appendTail(inlineBuf);
        text = inlineBuf.toString();

        text = RE_TABLE_BLOCK.matcher(text).replaceAll(zh ? "表格。" : "Table.");

        Matcher imgMatcher = RE_MD_IMAGE.matcher(text);
        StringBuffer imgBuf = new StringBuffer();
        while (imgMatcher.find()) {
            String alt = imgMatcher.group(1) == null ? "" : imgMatcher.group(1).trim();
            String replacement = alt.isEmpty()
                ? (zh ? "图片。" : "Image.")
                : (zh ? "图片：" + alt + "。" : "Image: " + alt + ".");
            imgMatcher.appendReplacement(imgBuf, Matcher.quoteReplacement(replacement));
        }
        imgMatcher.appendTail(imgBuf);
        text = imgBuf.toString();

        Matcher urlMatcher = RE_URL.matcher(text);
        StringBuffer urlBuf = new StringBuffer();
        while (urlMatcher.find()) {
            String replacement = zh ? "链接" : "link";
            try {
                String host = URI.create(urlMatcher.group()).getHost();
                if (host != null && !host.isEmpty()) {
                    if (host.startsWith("www.")) host = host.substring(4);
                    replacement = zh ? "链接到" + host : "link to " + host;
                }
            } catch (Exception ignored) { }
            urlMatcher.appendReplacement(urlBuf, Matcher.quoteReplacement(replacement));
        }
        urlMatcher.appendTail(urlBuf);
        text = urlBuf.toString();

        text = RE_MD_LINK.matcher(text).replaceAll("$1");
        text = RE_TYPELESS_MARKER.matcher(text).replaceAll("");
        text = RE_HTML_TAG.matcher(text).replaceAll("");
        text = RE_HEADING.matcher(text).replaceAll("");
        text = RE_BLOCKQUOTE.matcher(text).replaceAll("");
        text = RE_HR.matcher(text).replaceAll("");
        text = RE_BOLD_STAR.matcher(text).replaceAll("$1");
        text = RE_ITALIC_STAR.matcher(text).replaceAll("$1");
        text = RE_BOLD_UNDER.matcher(text).replaceAll("$1");
        text = RE_ITALIC_UNDER.matcher(text).replaceAll("$1");
        text = RE_STRIKE.matcher(text).replaceAll("$1");
        text = RE_UL_MARKER.matcher(text).replaceAll("");
        text = RE_OL_MARKER.matcher(text).replaceAll("");
        text = RE_STRAY_SYMBOLS.matcher(text).replaceAll(" ");
        return text.replaceAll("\\s+", " ").trim();
    }

    private static void updateButton(ImageButton control, String label, int icon) {
        control.setContentDescription(label);
        control.setTooltipText(label);
        control.setImageResource(icon);
    }

    void stopIfHidden() {
        if (button != null && !button.isShown()) stop();
    }

    void stop() {
        if (button == null) return;
        updateButton(button, "Read reply aloud", R.drawable.ic_speaker);
        button = null;
        playbackGeneration++;
        part = null;
        text = "";
        offset = 0;
        if (ready) engine.stop();
        if (focus != null) {
            audio.abandonAudioFocusRequest(focus);
            focus = null;
        }
    }

    private void fail(String message) {
        stop();
        failure.accept(message);
    }

    void close() {
        stop();
        engineGeneration++;
        if (engine != null) engine.shutdown();
        engine = null;
        ready = false;
    }
}
