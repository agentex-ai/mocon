package ai.agentex.mocon.mobile;

import android.Manifest;
import android.animation.LayoutTransition;
import android.animation.ObjectAnimator;
import android.animation.ValueAnimator;
import android.app.Activity;
import android.app.AlertDialog;
import android.app.DatePickerDialog;
import android.app.Dialog;
import android.app.TimePickerDialog;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.InsetDrawable;
import android.graphics.drawable.RippleDrawable;
import android.graphics.drawable.StateListDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.ContactsContract;
import android.provider.DocumentsContract;
import android.speech.RecognitionListener;
import android.speech.RecognizerIntent;
import android.speech.SpeechRecognizer;
import android.text.Editable;
import android.text.InputType;
import android.text.SpannableStringBuilder;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.text.format.DateUtils;
import android.text.format.Formatter;
import android.text.method.ArrowKeyMovementMethod;
import android.text.method.LinkMovementMethod;
import android.text.style.ClickableSpan;
import android.text.style.ForegroundColorSpan;
import android.text.style.RelativeSizeSpan;
import android.text.style.StyleSpan;
import android.util.Base64;
import android.view.Gravity;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageButton;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.MediaController;
import android.widget.PopupMenu;
import android.widget.ScrollView;
import android.widget.Spinner;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.VideoView;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.io.InputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.ByteArrayOutputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.time.DayOfWeek;
import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.ZoneId;
import java.time.format.DateTimeFormatter;
import java.time.format.FormatStyle;
import java.time.format.TextStyle;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.BooleanSupplier;
import java.util.function.Consumer;
import java.util.function.Supplier;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public final class MainActivity extends Activity {
    private MobileTheme theme;
    private String themeMode = MobileTheme.MODE_SYSTEM;
    private int BACKGROUND = 0xffffffff;
    private int CANVAS = 0xfff7f8f7;
    private int TINT = 0x18155844;
    private int INK = 0xff111a17;
    private int ACTION = 0xff155844;
    private int ACTION_END = 0xff226c53;
    private int NOTE = 0xff52625c;
    private int BORDER = 0x1611241e;
    private int WHITE = 0xffffffff;
    private static final int SELECT_MODEL = 101;
    private static final int SCAN_INVITE = 102;
    private static final int TAKE_PHOTO = 103;
    private static final int TAKE_RECORDING = 106;
    private static final int SELECT_DOCUMENT = 104;
    private static final int SELECT_VALEN = 105;
    private static final int SELECT_CONTACT_FIELD = 107;
    private static final int SELECT_LIBRARY_FILES = 108;
    private static final int SAVE_LIBRARY_SITE = 109;
    private static final int ALLOW_TASK_PUSH = 110;
    private static final int VOICE_INPUT = 111;
    private static final int ALLOW_VOICE_INPUT = 112;
    private static final String LIBRARY_SITE_CACHE = "library-site-[a-f0-9-]{36}\\.html";
    // ponytail: recognize Mocon's citation links. Use a Markdown renderer if richer reply formatting is needed.
    private static final Pattern SOURCE_LINK = Pattern.compile(
        "\\[((?:\\\\.|[^\\]\\\\\\r\\n]){1,256})\\]\\((mocon-(?:attachment|library|context|memory|wiki|web|conversation):[a-zA-Z0-9/]{3,128})\\)");

    private final Handler main = new Handler(Looper.getMainLooper());
    private final ExecutorService net = Executors.newFixedThreadPool(2);
    private volatile EdgeClient edge;
    private EdgeClient pushPermissionClient;
    private Button pushPermissionButton;
    private Dialog projectDialog;
    private LocalWorker local;
    private LocalIntent localIntent;
    private ReplySpeech replySpeech;
    private boolean autoReadReplies;
    private Object replySpeechSession;
    private LinearLayout page;
    private LinearLayout screenFrame;
    private FrameLayout threadOverlay;
    private LinearLayout threadBottomDock;
    private View threadScrollDown;
    private LinearLayout headingBar;
    private TextView headingTitle;
    private TextView headingSubtitle;
    private TextView status;
    private TextView reply;
    private LinearLayout replyCards;
    private LinearLayout replyFooter;
    private ImageButton readReply;
    private ImageButton regenReplyBtn;
    private View thinkingDot;
    private ObjectAnimator thinkingPulse;
    private boolean activeRunStreaming;
    private Runnable syncComposerButton;
    private String committedReply = "";
    private String replyBody;
    private int committedLength;
    private String revealTargetBody = "";
    private String revealedReplyBody = "";
    private int revealCommittedLength;
    private String revealRunId;
    private long lastTargetUpdateMs;
    private Runnable revealTick;
    private SpeechRecognizer voiceRecognizer;
    private EditText voiceTargetInput;
    private ImageButton voiceMicButton;
    private Runnable pendingVoiceStart;
    private TextView runState;
    private TextView runError;
    private TextView runPrompt;
    private LinearLayout runControls;
    private LinearLayout runActions;
    private LinearLayout runEvents;
    private int shownActivities;
    private Button executionChooser;
    private final Map<String, String> workerNames = new LinkedHashMap<>();
    private LinearLayout photoInbox;
    private String photosFingerprint = "";
    private boolean uploadingPhoto;
    private JSONObject captureRequest;
    private String captureHome;
    private String captureDevice;
    private String activeRun;
    private Runnable pageBack;
    private String pendingScheduleRequest;
    private String pendingScheduleKey;
    private boolean savingSchedule;
    private String workerAlias;
    private String pendingPrompt;
    private String pendingTask;
    private String pendingWorkflow;
    private String pendingConsultation;
    private String pendingKey;
    private final Map<String, String> pendingFiles = new LinkedHashMap<>();
    private final Map<String, String> pendingDocuments = new LinkedHashMap<>();
    private final List<String> pendingBranchAttachments = new ArrayList<>();
    private String branchRun;
    private String branchKey;
    private ComposeDraft composeDraft;
    private Conversation conversation;
    private Consumer<Uri> documentPicked;
    private Consumer<List<Uri>> libraryFilesPicked;
    private File librarySiteToSave;
    private boolean preparingLibrarySite;
    private Consumer<Uri> contactFieldPicked;
    private String currentScreen;
    private volatile boolean foreground;
    private volatile int lifecycleId;
    private boolean readingRun;
    private boolean importing;
    private boolean handingOff;
    private volatile int viewId;
    private String controlsFingerprint = "";
    private final Runnable refreshRun = this::loadRun;
    private final Runnable refreshPhotos = this::loadPhotoRequests;
    private final Runnable refreshSharedHistory = this::syncSharedHistory;
    private SessionWatch sessionWatch;
    private TaskFilter taskFilter = TaskFilter.CURRENT;
    private EdgeClient taskSearchClient;
    private String taskQuery = "";
    private Runnable openTaskSearchBar;
    private Runnable refreshTasksInPlace;
    private int insetLeft;
    private int insetTop;
    private int insetRight;
    private int insetBottom;
    private boolean hasInsets;

    private enum TaskFilter {
        CURRENT("当前任务", "Current tasks", "", "暂无当前任务。", "No current tasks."),
        PINNED("置顶任务", "Pinned tasks", "pinned=true", "暂无置顶任务。", "No pinned tasks."),
        ARCHIVED("已归档", "Archived tasks", "archived=true", "暂无已归档任务。", "No archived tasks.");

        private final String zhLabel;
        final String label;
        final String query;
        private final String zhEmpty;
        final String empty;

        TaskFilter(String zhLabel, String label, String query, String zhEmpty, String empty) {
            this.zhLabel = zhLabel;
            this.label = label;
            this.query = query;
            this.zhEmpty = zhEmpty;
            this.empty = empty;
        }

        String displayLabel() { return MobileSheet.t(zhLabel, label); }
        String displayEmpty() { return MobileSheet.t(zhEmpty, empty); }

        String path(String before) {
            String cursor = before == null ? "" : "before=" + Uri.encode(before);
            if (query.isEmpty()) return cursor.isEmpty() ? "tasks" : "tasks?" + cursor;
            return "tasks?" + query + (cursor.isEmpty() ? "" : "&" + cursor);
        }
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        themeMode = getPreferences(MODE_PRIVATE).getString(MobileTheme.PREF_THEME_MODE, MobileTheme.MODE_SYSTEM);
        applyTheme();
        local = new LocalWorker(this);
        localIntent = new LocalIntent(this);
        replySpeech = new ReplySpeech(getApplicationContext(), main, this::message);
        autoReadReplies = getPreferences(MODE_PRIVATE).getBoolean("auto_read_replies", false);
        if (state != null) {
            captureHome = state.getString("capture_home");
            captureDevice = state.getString("capture_device");
            String saved = state.getString("capture_request");
            try { if (saved != null) captureRequest = new JSONObject(saved); }
            catch (org.json.JSONException ignored) { }
            String site = state.getString("library_site_to_save");
            if (site != null && site.matches(LIBRARY_SITE_CACHE)) librarySiteToSave = new File(getCacheDir(), site);
        }
        File[] expired = getCacheDir().listFiles(file -> {
            long minutes = (System.currentTimeMillis() - file.lastModified()) / 60000;
            return (minutes >= 15 && file.getName().matches("phone-photo-[a-f0-9]{32}\\.jpg"))
                || (minutes >= 15 && file.getName().matches("phone-recording-([a-f0-9]{32}|draft-[0-9]+)\\.wav"))
                || (minutes >= 30 && (file.getName().matches("document-upload-[a-f0-9-]{36}\\.tmp")
                    || file.getName().matches("source-preview-[a-zA-Z0-9-]+\\.pdf")
                    || file.getName().matches("video-preview-[0-9-]+\\.mp4")
                    || (!file.equals(librarySiteToSave) && file.getName().matches(LIBRARY_SITE_CACHE))));
        });
        if (expired != null) for (File file : expired) file.delete();
        try {
            boolean personal = EdgeClient.personalSelected(this,
                getPreferences(MODE_PRIVATE).getBoolean("personal_selected", false));
            if (!personal || TaskPush.OPEN_INBOX.equals(getIntent().getAction())) edge = EdgeClient.restore(this);
            if (edge == null) openPersonal(!personal, false);
            else showTasks();
        } catch (Exception error) {
            openPersonal(true, false);
        }
        if (state == null) readWorkspaceIntent(getIntent());
    }

    @Override protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        readWorkspaceIntent(intent);
    }

    private void readWorkspaceIntent(Intent intent) {
        if (Intent.ACTION_VIEW.equals(intent.getAction()) && intent.getData() != null) {
            openInvitation(intent.getDataString(), false);
        } else if (TaskPush.OPEN_INBOX.equals(intent.getAction()) && !TaskPush.device(this).isEmpty()) {
            if (edge == null || edge.isPersonal()) openShared();
            EdgeClient client = edge;
            if (client != null && client.deviceId.equals(TaskPush.device(this))) {
                EdgeClient.selectWorkspace(this, false);
                fetch(() -> client.get("capabilities"), capabilities -> {
                    if (capabilities.optBoolean("notification_inbox")) {
                        showNotifications(null, capabilities, false);
                    }
                }, null, () -> edge == client, this::report);
            }
        }
    }

    @Override public void onStart() {
        super.onStart();
        foreground = true;
        if (FcmService.AVAILABLE && !TaskPush.device(this).isEmpty()) {
            net.execute(() -> TaskPush.reconnect(getApplicationContext()));
        }
        if (edge != null && workerAlias != null) local.start(edge, workerAlias, false);
        if (activeRun != null) loadRun();
        if (photoInbox != null) loadPhotoRequests();
        scheduleSessionSync(0);
    }

    @Override protected void onResume() {
        super.onResume();
        replySpeechSession = new Object();
    }

    @Override protected void onPause() {
        replySpeechSession = null;
        if (conversation != null) conversation.autoReadRun = null;
        replySpeech.stop();
        super.onPause();
    }

    @Override public void onStop() {
        foreground = false;
        lifecycleId++;
        handingOff = false;
        if (executionChooser != null) executionChooser.setEnabled(true);
        main.removeCallbacks(refreshRun);
        main.removeCallbacks(refreshPhotos);
        main.removeCallbacks(refreshSharedHistory);
        if (revealTick != null) {
            main.removeCallbacks(revealTick);
            revealTick = null;
        }
        stopVoiceInput();
        replyCards = null;
        replyFooter = null;
        regenReplyBtn = null;
        if (thinkingPulse != null) {
            thinkingPulse.cancel();
            thinkingPulse = null;
        }
        thinkingDot = null;
        activeRunStreaming = false;
        syncComposerButton = null;
        revealTargetBody = "";
        revealedReplyBody = "";
        revealRunId = null;
        local.stop();
        localIntent.stop();
        super.onStop();
    }

    @Override public void onDestroy() {
        leaveDocumentDraft();
        replySpeech.close();
        viewId++;
        main.removeCallbacksAndMessages(null);
        net.shutdownNow();
        closeEdge();
        local.close();
        localIntent.close();
        super.onDestroy();
    }

    @Override protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        if (librarySiteToSave != null) state.putString("library_site_to_save", librarySiteToSave.getName());
        if (captureRequest != null) {
            state.putString("capture_request", captureRequest.toString());
            state.putString("capture_home", captureHome);
            state.putString("capture_device", captureDevice);
        }
    }

    @SuppressWarnings("deprecation")
    @Override public void onBackPressed() {
        if (pageBack != null) pageBack.run();
        else if ("notifications".equals(currentScreen)) showTasks();
        else super.onBackPressed();
    }

    private void applyTheme() {
        theme = MobileTheme.resolve(this, themeMode);
        BACKGROUND = theme.background;
        CANVAS = theme.canvas;
        TINT = theme.accentSoft;
        INK = theme.ink;
        ACTION = theme.accent;
        ACTION_END = theme.accentEnd;
        NOTE = theme.note;
        BORDER = theme.border;
        WHITE = theme.surface;
        theme.applySystemBars(this);
    }

    private void setThemeMode(String mode) {
        if (Objects.equals(themeMode, mode)) return;
        themeMode = mode;
        getPreferences(MODE_PRIVATE).edit().putString(MobileTheme.PREF_THEME_MODE, mode).apply();
        applyTheme();
        showSettings();
    }

    @Override public void onConfigurationChanged(Configuration newConfig) {
        super.onConfigurationChanged(newConfig);
        if (MobileTheme.MODE_SYSTEM.equals(themeMode)) {
            boolean wasDark = theme != null && theme.dark;
            applyTheme();
            if (theme.dark != wasDark) {
                if ("settings".equals(currentScreen)) showSettings();
                else if ("plans".equals(currentScreen)) showSchedules(null, true, false);
                else if ("artifacts".equals(currentScreen)) showArtifacts("", null);
                else if ("thread".equals(currentScreen) && conversation != null) showConversation(conversation.task);
                else if ("tasks".equals(currentScreen)) showTasks();
            }
        }
    }

    private int dp(int distance) {
        return Math.round(distance * getResources().getDisplayMetrics().density);
    }

    private void screen(String kind, String title) {
        screen(kind, title, null, null);
    }

    private ScrollView screen(String kind, String title, String backLabel, Runnable back) {
        applyTheme();
        leaveDocumentDraft();
        replySpeech.stop();
        conversation = null;
        contactFieldPicked = null;
        libraryFilesPicked = null;
        main.removeCallbacks(refreshRun);
        main.removeCallbacks(refreshPhotos);
        main.removeCallbacks(refreshSharedHistory);
        if (revealTick != null) {
            main.removeCallbacks(revealTick);
            revealTick = null;
        }
        stopVoiceInput();
        replyCards = null;
        replyFooter = null;
        regenReplyBtn = null;
        if (thinkingPulse != null) {
            thinkingPulse.cancel();
            thinkingPulse = null;
        }
        thinkingDot = null;
        activeRunStreaming = false;
        syncComposerButton = null;
        revealTargetBody = "";
        revealedReplyBody = "";
        revealRunId = null;
        sessionWatch = null;
        photoInbox = null;
        photosFingerprint = "";
        handingOff = false;
        activeRun = null;
        executionChooser = null;
        pageBack = back;
        readingRun = false;
        controlsFingerprint = "";
        threadOverlay = null;
        threadBottomDock = null;
        threadScrollDown = null;
        headingTitle = null;
        headingSubtitle = null;
        openTaskSearchBar = null;
        refreshTasksInPlace = null;
        viewId++;
        currentScreen = kind;
        if (Build.VERSION.SDK_INT >= 30 && !hasInsets) {
            WindowInsets rootInsets = getWindow().getDecorView().getRootWindowInsets();
            if (rootInsets != null) {
                android.graphics.Insets sys = rootInsets.getInsets(WindowInsets.Type.systemBars()
                    | WindowInsets.Type.displayCutout());
                insetLeft = sys.left;
                insetTop = sys.top;
                insetRight = sys.right;
                insetBottom = sys.bottom;
                hasInsets = true;
            }
        }
        boolean thread = "thread".equals(kind);
        boolean primaryTab = "tasks".equals(kind) || "plans".equals(kind)
            || "artifacts".equals(kind) || "settings".equals(kind);
        boolean compactHeader = thread || "settings".equals(kind) || "pair".equals(kind);
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.setClipToPadding(false);
        scroll.setVerticalScrollBarEnabled(false);

        int gutter = dp(Math.max(18, (getResources().getConfiguration().screenWidthDp - 660) / 2));
        page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setFocusableInTouchMode(true);
        scroll.addView(page);

        if (thread) {
            FrameLayout overlay = new FrameLayout(this);
            overlay.setBackgroundColor(theme.background);
            overlay.setFocusableInTouchMode(true);
            threadOverlay = overlay;
            screenFrame = null;

            page.setPadding(gutter + insetLeft, insetTop + dp(76), gutter + insetRight, insetBottom + dp(116));
            overlay.addView(scroll, new FrameLayout.LayoutParams(-1, -1));

            // Top fade scrim + floating WorkBuddy/ChatGPT header chrome
            FrameLayout topBarWrap = new FrameLayout(this);
            topBarWrap.setBackground(new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
                theme.topScrimColors()));
            topBarWrap.setPadding(insetLeft, insetTop, insetRight, 0);
            LinearLayout headerStack = new LinearLayout(this);
            headerStack.setOrientation(LinearLayout.VERTICAL);
            headerStack.setPadding(gutter - dp(4), dp(8), gutter - dp(4), dp(14));
            topBarWrap.addView(headerStack, new FrameLayout.LayoutParams(-1, -2));

            headingBar = new LinearLayout(this);
            headingBar.setGravity(Gravity.CENTER_VERTICAL);
            headerStack.addView(headingBar, new LinearLayout.LayoutParams(-1, -2));

            // Left floating circular back-to-tabs pill (zero navigation dead-ends)
            ImageButton backBtn = floatingCircleButton(
                MobileSheet.t("返回任务列表", "Back to tasks"),
                R.drawable.ic_back,
                () -> {
                    if (pageBack != null) pageBack.run();
                    else showTasks();
                });
            LinearLayout.LayoutParams backLp = new LinearLayout.LayoutParams(dp(42), dp(42));
            backLp.setMarginEnd(dp(10));
            headingBar.addView(backBtn, backLp);

            // Center two-line title + clickable device/workspace subtitle
            LinearLayout titleBlock = new LinearLayout(this);
            titleBlock.setOrientation(LinearLayout.VERTICAL);
            titleBlock.setGravity(Gravity.CENTER_VERTICAL);
            titleBlock.setPadding(dp(2), dp(2), dp(6), dp(2));
            titleBlock.setOnClickListener(v -> showWorkspaceSheet());
            LinearLayout.LayoutParams titleLp = new LinearLayout.LayoutParams(0, -2, 1);
            headingBar.addView(titleBlock, titleLp);

            headingTitle = new TextView(this);
            headingTitle.setText(title);
            headingTitle.setTextSize(15);
            headingTitle.setTextColor(INK);
            headingTitle.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
            headingTitle.setMaxLines(1);
            headingTitle.setEllipsize(TextUtils.TruncateAt.END);
            if (Build.VERSION.SDK_INT >= 28) headingTitle.setAccessibilityHeading(true);
            titleBlock.addView(headingTitle);

            LinearLayout subRow = new LinearLayout(this);
            subRow.setGravity(Gravity.CENTER_VERTICAL);
            subRow.setPadding(0, dp(2), 0, 0);
            titleBlock.addView(subRow);

            View onlineDot = new View(this);
            onlineDot.setBackground(theme.dot(this, theme.online));
            LinearLayout.LayoutParams dotLp = new LinearLayout.LayoutParams(dp(7), dp(7));
            dotLp.setMarginEnd(dp(5));
            subRow.addView(onlineDot, dotLp);

            headingSubtitle = new TextView(this);
            headingSubtitle.setText(edge != null && edge.isPersonal()
                ? MobileSheet.t("手机本地", "On this phone")
                : MobileSheet.t("我的电脑", "My computer"));
            headingSubtitle.setTextSize(12);
            headingSubtitle.setTextColor(NOTE);
            headingSubtitle.setMaxLines(1);
            headingSubtitle.setEllipsize(TextUtils.TruncateAt.END);
            headingSubtitle.setCompoundDrawablePadding(dp(2));
            headingSubtitle.setCompoundDrawablesRelative(null, null,
                icon(R.drawable.ic_chevron_right, 13, theme.muted), null);
            subRow.addView(headingSubtitle);

            status = text(headerStack, "", 13, NOTE, false);
            status.setPadding(dp(4), dp(6), dp(4), dp(2));
            status.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
            status.setVisibility(View.GONE);

            overlay.addView(topBarWrap, new FrameLayout.LayoutParams(-1, -2, Gravity.TOP));

            // Bottom fade scrim + floating scroll-to-bottom pill + composer host
            threadBottomDock = new LinearLayout(this);
            threadBottomDock.setOrientation(LinearLayout.VERTICAL);
            threadBottomDock.setGravity(Gravity.CENTER_HORIZONTAL);
            threadBottomDock.setBackground(new GradientDrawable(GradientDrawable.Orientation.BOTTOM_TOP,
                theme.bottomScrimColors()));
            threadBottomDock.setPadding(gutter - dp(4) + insetLeft, dp(18), gutter - dp(4) + insetRight, insetBottom + dp(10));

            ImageButton scrollDown = floatingCircleButton("Scroll to bottom", R.drawable.ic_down, () -> {
                if (conversation != null) conversation.toEnd();
            });
            scrollDown.setVisibility(View.GONE);
            LinearLayout.LayoutParams downLp = new LinearLayout.LayoutParams(dp(36), dp(36));
            downLp.bottomMargin = dp(8);
            threadBottomDock.addView(scrollDown, downLp);
            threadScrollDown = scrollDown;

            overlay.addView(threadBottomDock, new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM));

            if (Build.VERSION.SDK_INT >= 30) {
                overlay.setOnApplyWindowInsetsListener((view, value) -> {
                    android.graphics.Insets inset = value.getInsets(WindowInsets.Type.systemBars()
                        | WindowInsets.Type.displayCutout());
                    insetLeft = inset.left;
                    insetTop = inset.top;
                    insetRight = inset.right;
                    insetBottom = inset.bottom;
                    hasInsets = true;
                    int keyboard = value.getInsets(WindowInsets.Type.ime()).bottom;
                    int bottom = Math.max(inset.bottom, keyboard);
                    if (topBarWrap.getPaddingLeft() != inset.left || topBarWrap.getPaddingTop() != inset.top
                        || topBarWrap.getPaddingRight() != inset.right) {
                        topBarWrap.setPadding(inset.left, inset.top, inset.right, 0);
                    }
                    int dockLeft = gutter - dp(4) + inset.left;
                    int dockRight = gutter - dp(4) + inset.right;
                    int dockBottom = bottom + dp(10);
                    if (threadBottomDock.getPaddingLeft() != dockLeft || threadBottomDock.getPaddingRight() != dockRight
                        || threadBottomDock.getPaddingBottom() != dockBottom) {
                        threadBottomDock.setPadding(dockLeft, dp(18), dockRight, dockBottom);
                    }
                    int topPad = inset.top + dp(76);
                    int botPad = bottom + dp(116);
                    if (page.getPaddingTop() != topPad || page.getPaddingBottom() != botPad
                        || page.getPaddingLeft() != gutter + inset.left) {
                        boolean follow = conversation != null && conversation.scroll == scroll && conversation.nearEnd();
                        page.setPadding(gutter + inset.left, topPad, gutter + inset.right, botPad);
                        if (follow) conversation.toEnd();
                    }
                    return value;
                });
            }

            setContentView(overlay);
            if (Build.VERSION.SDK_INT >= 30) {
                getWindow().setDecorFitsSystemWindows(false);
                overlay.requestApplyInsets();
            }
            overlay.requestFocus();
            scroll.setAlpha(0.92f);
            scroll.animate().alpha(1f).setDuration(110).start();
            return scroll;
        }

        LinearLayout frame = new LinearLayout(this);
        frame.setOrientation(LinearLayout.VERTICAL);
        View root = primaryTab ? frame : scroll;
        screenFrame = primaryTab ? frame : null;
        root.setBackgroundColor(theme.canvas);
        root.setPadding(insetLeft, insetTop, insetRight, insetBottom);
        if (Build.VERSION.SDK_INT >= 30) {
            root.setOnApplyWindowInsetsListener((view, value) -> {
                android.graphics.Insets inset = value.getInsets(WindowInsets.Type.systemBars()
                    | WindowInsets.Type.displayCutout());
                insetLeft = inset.left;
                insetTop = inset.top;
                insetRight = inset.right;
                insetBottom = inset.bottom;
                hasInsets = true;
                int keyboard = value.getInsets(WindowInsets.Type.ime()).bottom;
                int bottom = Math.max(inset.bottom, keyboard);
                if (view.getPaddingLeft() != inset.left || view.getPaddingTop() != inset.top
                    || view.getPaddingRight() != inset.right || view.getPaddingBottom() != bottom) {
                    view.setPadding(inset.left, inset.top, inset.right, bottom);
                }
                return value;
            });
        }
        page.setPadding(gutter, dp(12), gutter, dp(24));
        if (primaryTab) {
            frame.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
        }
        setContentView(root);
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            root.requestApplyInsets();
        }
        scroll.setAlpha(0.92f);
        scroll.animate().alpha(1f).setDuration(110).start();
        if (back != null && !compactHeader && !primaryTab) quiet(page, backLabel, back);
        headingBar = new LinearLayout(this);
        headingBar.setGravity(Gravity.CENTER_VERTICAL);
        page.addView(headingBar);
        if (back != null && compactHeader && !primaryTab) {
            ImageButton backBtn = floatingCircleButton(backLabel, R.drawable.ic_back, back);
            LinearLayout.LayoutParams bp = new LinearLayout.LayoutParams(dp(40), dp(40));
            bp.setMarginEnd(dp(10));
            headingBar.addView(backBtn, bp);
        }
        TextView heading = text(headingBar, title, primaryTab ? 24 : compactHeader ? 20 : 28, INK, true);
        heading.setLayoutParams(new LinearLayout.LayoutParams(0, -2, 1));
        if (Build.VERSION.SDK_INT >= 28) heading.setAccessibilityHeading(true);
        headingTitle = heading;
        status = text(page, "", 14, NOTE, false);
        status.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        status.setVisibility(View.GONE);
        if (primaryTab) addBottomNavigation(kind);
        return scroll;
    }

    private ImageButton floatingCircleButton(String label, int iconRes, Runnable action) {
        ImageButton btn = new ImageButton(this);
        btn.setContentDescription(label);
        btn.setImageDrawable(icon(iconRes, 19, INK));
        btn.setScaleType(ImageView.ScaleType.CENTER);
        btn.setBackgroundTintList(null);
        btn.setBackground(new RippleDrawable(
            ColorStateList.valueOf(theme.rippleAccent),
            theme.rounded(this, theme.pillBg, 24, theme.pillBorder),
            theme.rounded(this, 0xffffffff, 24, 0)));
        btn.setElevation(dp(4));
        btn.setPadding(0, 0, 0, 0);
        btn.setOnClickListener(v -> action.run());
        return btn;
    }

    private LinearLayout floatingCapsule(LinearLayout parent) {
        LinearLayout capsule = new LinearLayout(this);
        capsule.setOrientation(LinearLayout.HORIZONTAL);
        capsule.setGravity(Gravity.CENTER_VERTICAL);
        capsule.setPadding(dp(3), 0, dp(3), 0);
        capsule.setBackground(theme.rounded(this, theme.pillBg, 21, theme.pillBorder));
        capsule.setElevation(dp(4));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-2, dp(42));
        lp.setMarginStart(dp(6));
        parent.addView(capsule, lp);
        return capsule;
    }

    private ImageButton capsuleIconButton(LinearLayout capsule, String label, int iconRes, Runnable action) {
        ImageButton btn = new ImageButton(this);
        btn.setContentDescription(label);
        btn.setImageDrawable(icon(iconRes, 19, INK));
        btn.setScaleType(ImageView.ScaleType.CENTER);
        btn.setBackgroundTintList(null);
        btn.setBackground(new RippleDrawable(
            ColorStateList.valueOf(theme.rippleAccent), null, theme.rounded(this, 0xffffffff, 18, 0)));
        btn.setPadding(0, 0, 0, 0);
        btn.setOnClickListener(v -> action.run());
        capsule.addView(btn, new LinearLayout.LayoutParams(dp(38), dp(38)));
        return btn;
    }

    private TextView text(LinearLayout parent, String label, int size, int color, boolean bold) {
        TextView view = new TextView(this);
        view.setText(label);
        view.setTextSize(size);
        view.setTextColor(color);
        if (bold) view.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
        view.setPadding(0, dp(6), 0, dp(6));
        parent.addView(view);
        return view;
    }

    private Button button(LinearLayout parent, String label, Runnable action) {
        Button view = new Button(this);
        view.setText(label);
        view.setTextSize(15);
        view.setMinimumHeight(dp(48));
        view.setMinHeight(dp(48));
        view.setMinimumWidth(dp(48));
        view.setMinWidth(dp(48));
        view.setAllCaps(false);
        view.setGravity(Gravity.CENTER);
        view.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        view.setLetterSpacing(0);
        view.setStateListAnimator(null);
        view.setOnClickListener(v -> action.run());
        int width = parent.getOrientation() == LinearLayout.VERTICAL ? -1 : -2;
        LinearLayout.LayoutParams layout = new LinearLayout.LayoutParams(width, -2);
        if (width == -1) layout.bottomMargin = dp(8);
        parent.addView(view, layout);
        buttonSurface(view, WHITE, INK, BORDER);
        return view;
    }

    private Button primary(LinearLayout parent, String label, Runnable action) {
        Button view = button(parent, label, action);
        buttonSurface(view, ACTION, theme.dark ? 0xff0c1f18 : 0xffffffff, 0);
        return view;
    }

    private Button quiet(LinearLayout parent, String label, Runnable action) {
        Button view = button(parent, label, action);
        buttonSurface(view, 0, ACTION, 0);
        view.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        return view;
    }

    private void buttonSurface(Button view, int fill, int ink, int border) {
        view.setBackgroundTintList(null);
        view.setBackground(actionSurface(fill, border, 14));
        view.setPadding(dp(15), dp(10), dp(15), dp(10));
        view.setTextColor(actionInk(ink));
    }

    private ColorStateList actionInk(int ink) {
        return new ColorStateList(new int[][]{{-android.R.attr.state_enabled}, {}}, new int[]{theme.muted, ink});
    }

    private StateListDrawable actionSurface(int fill, int border, int radius) {
        boolean isPrimary = fill == ACTION;
        ColorStateList ripple = ColorStateList.valueOf(isPrimary ? theme.rippleLight : theme.rippleAccent);
        GradientDrawable normal = surface(fill, radius, border);
        GradientDrawable focused = surface(fill, radius, isPrimary ? theme.actionInk : ACTION);
        if (isPrimary) {
            int[] colors = {ACTION, ACTION_END};
            normal.setOrientation(GradientDrawable.Orientation.LEFT_RIGHT);
            normal.setColors(colors);
            focused.setOrientation(GradientDrawable.Orientation.LEFT_RIGHT);
            focused.setColors(colors);
        }
        StateListDrawable states = new StateListDrawable();
        states.addState(new int[]{-android.R.attr.state_enabled}, surface(theme.disabledBg, radius, 0));
        states.addState(new int[]{android.R.attr.state_focused}, new RippleDrawable(ripple,
            focused, surface(0xffffffff, radius, 0)));
        states.addState(new int[0], new RippleDrawable(ripple, normal, surface(0xffffffff, radius, 0)));
        return states;
    }

    private ImageButton iconButton(LinearLayout parent, String label, int icon, boolean primary, Runnable action) {
        ImageButton view = new ImageButton(this);
        view.setContentDescription(label);
        view.setImageResource(icon);
        view.setImageTintList(actionInk(primary ? theme.actionInk : INK));
        view.setScaleType(ImageView.ScaleType.CENTER);
        view.setBackgroundTintList(null);
        int fill = primary ? theme.actionBg : 0;
        view.setBackground(new InsetDrawable(actionSurface(fill, 0, 24), dp(4)));
        view.setPadding(0, 0, 0, 0);
        view.setOnClickListener(v -> action.run());
        parent.addView(view, new LinearLayout.LayoutParams(dp(46), dp(46)));
        return view;
    }

    private void addBottomNavigation(String activeTab) {
        if (screenFrame == null) return;
        LinearLayout wrapper = new LinearLayout(this);
        wrapper.setOrientation(LinearLayout.VERTICAL);
        wrapper.setBackgroundColor(theme.navBg);

        View topHairline = new View(this);
        topHairline.setBackgroundColor(BORDER);
        wrapper.addView(topHairline, new LinearLayout.LayoutParams(-1, Math.max(1, dp(1))));

        LinearLayout nav = new LinearLayout(this);
        nav.setGravity(Gravity.CENTER);
        nav.setPadding(dp(8), dp(6), dp(8), dp(8));
        wrapper.addView(nav, new LinearLayout.LayoutParams(-1, -2));
        screenFrame.addView(wrapper, new LinearLayout.LayoutParams(-1, -2));

        bottomNavigationItem(nav, MobileSheet.t("任务", "Tasks"), R.drawable.ic_task, "tasks".equals(activeTab), () -> {
            if (!"tasks".equals(activeTab)) showTasks();
        });
        bottomNavigationItem(nav, MobileSheet.t("计划", "Plans"), R.drawable.ic_alarm, "plans".equals(activeTab), () -> {
            if (!"plans".equals(activeTab)) showSchedules(null, true, false);
        });
        bottomNavigationItem(nav, MobileSheet.t("文件", "Files"), R.drawable.ic_compass, "artifacts".equals(activeTab), () -> {
            if (!"artifacts".equals(activeTab)) showArtifacts("", null);
        });
        bottomNavigationItem(nav, MobileSheet.t("我的", "Me"), R.drawable.ic_person, "settings".equals(activeTab), () -> {
            if (!"settings".equals(activeTab)) showSettings();
        });
    }

    private void bottomNavigationItem(LinearLayout parent, String label, int resource,
                                      boolean selected, Runnable action) {
        LinearLayout item = new LinearLayout(this);
        item.setOrientation(LinearLayout.VERTICAL);
        item.setGravity(Gravity.CENTER);
        item.setPadding(dp(6), dp(4), dp(6), dp(3));
        item.setContentDescription(label);
        item.setOnClickListener(view -> action.run());
        ImageView image = new ImageView(this);
        image.setImageDrawable(icon(resource, 21, selected ? INK : theme.muted));
        image.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        item.addView(image, new LinearLayout.LayoutParams(dp(28), dp(24)));
        TextView title = new TextView(this);
        title.setText(label);
        title.setTextSize(11);
        title.setTextColor(selected ? INK : theme.muted);
        title.setTypeface(Typeface.DEFAULT, selected ? Typeface.BOLD : Typeface.NORMAL);
        item.addView(title, new LinearLayout.LayoutParams(-2, -2));
        LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(0, -2, 1);
        size.setMargins(dp(2), 0, dp(2), 0);
        parent.addView(item, size);
    }

    private void showWorkspaceSheet() {
        boolean saved = EdgeClient.hasSavedPairing(this);
        if (!saved) {
            showPairing();
            return;
        }
        Dialog sheet = new Dialog(this);
        sheet.requestWindowFeature(Window.FEATURE_NO_TITLE);
        sheet.setCanceledOnTouchOutside(true);
        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setPadding(dp(20), dp(12), dp(20), dp(22));
        panel.setBackground(theme.rounded(this, theme.surface, 26, BORDER));

        View handle = new View(this);
        handle.setBackground(theme.rounded(this, theme.muted, 4, 0));
        handle.setAlpha(0.35f);
        LinearLayout.LayoutParams handleLp = new LinearLayout.LayoutParams(dp(36), dp(4));
        handleLp.gravity = Gravity.CENTER_HORIZONTAL;
        handleLp.bottomMargin = dp(12);
        panel.addView(handle, handleLp);

        text(panel, "Workspace & device", 17, INK, true);
        boolean personal = edge != null && edge.isPersonal();

        Button sharedRow = button(panel, (personal ? "" : "●  ") + "Shared workspace\nHome node · Cross-device handoff", () -> {
            sheet.dismiss();
            if (personal) openShared();
        });
        sharedRow.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        buttonSurface(sharedRow, !personal ? theme.accentSoft : theme.surfaceAlt, INK, !personal ? ACTION : 0);

        Button phoneRow = button(panel, (personal ? "●  " : "") + "On this phone\nPrivate on-device workspace", () -> {
            sheet.dismiss();
            if (!personal) openPersonal(false, true);
        });
        phoneRow.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        buttonSurface(phoneRow, personal ? theme.accentSoft : theme.surfaceAlt, INK, personal ? ACTION : 0);

        Button pairRow = quiet(panel, "Pair a different device", () -> {
            sheet.dismiss();
            showPairing();
        });
        pairRow.setCompoundDrawablePadding(dp(8));
        pairRow.setCompoundDrawablesRelative(icon(R.drawable.ic_add, 18, ACTION), null, null, null);

        sheet.setContentView(panel);
        sheet.show();
        Window window = sheet.getWindow();
        if (window != null) {
            window.setBackgroundDrawable(new ColorDrawable(0));
            int width = Math.min(540, getResources().getConfiguration().screenWidthDp - 16);
            window.setLayout(dp(width), -2);
            window.setGravity(Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL);
        }
    }

    private void openTaskDrawer() {
        EdgeClient client = edge;
        if (client == null) {
            showTasks();
            return;
        }
        Dialog drawer = new Dialog(this);
        drawer.requestWindowFeature(Window.FEATURE_NO_TITLE);
        drawer.setCanceledOnTouchOutside(true);

        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setBackgroundColor(theme.surface);
        panel.setPadding(dp(16), dp(20), dp(16), dp(18));

        // Brand header
        LinearLayout top = new LinearLayout(this);
        top.setGravity(Gravity.CENTER_VERTICAL);
        top.setPadding(0, dp(4), 0, dp(12));
        panel.addView(top, new LinearLayout.LayoutParams(-1, -2));

        ImageView mark = new ImageView(this);
        mark.setImageResource(R.drawable.ic_mocon_brand);
        LinearLayout.LayoutParams markLp = new LinearLayout.LayoutParams(dp(30), dp(30));
        markLp.setMarginEnd(dp(10));
        top.addView(mark, markLp);

        TextView brandTitle = text(top, "Mocon", 18, INK, true);
        brandTitle.setLayoutParams(new LinearLayout.LayoutParams(0, -2, 1));

        ImageButton closeBtn = iconButton(top, "Close", R.drawable.ic_close, false, drawer::dismiss);
        closeBtn.setLayoutParams(new LinearLayout.LayoutParams(dp(38), dp(38)));

        // Quick New Task + All Tasks actions
        Button newChatBtn = primary(panel, "New task", () -> {
            drawer.dismiss();
            showConversation(null);
        });
        newChatBtn.setCompoundDrawablePadding(dp(8));
        newChatBtn.setCompoundDrawablesRelative(
            icon(R.drawable.ic_new_chat, 18, theme.dark ? 0xff0c1f18 : 0xffffffff), null, null, null);

        Button allTasksBtn = button(panel, "All tasks & search", () -> {
            drawer.dismiss();
            showTasks();
        });
        allTasksBtn.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        buttonSurface(allTasksBtn, theme.surfaceAlt, INK, 0);
        allTasksBtn.setCompoundDrawablePadding(dp(10));
        allTasksBtn.setCompoundDrawablesRelative(icon(R.drawable.ic_search, 18, NOTE), null, null, null);

        TextView recentLabel = text(panel, "Recent tasks", 12, theme.muted, true);
        recentLabel.setPadding(dp(4), dp(10), dp(4), dp(4));

        ScrollView listScroll = new ScrollView(this);
        LinearLayout list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        listScroll.addView(list);
        panel.addView(listScroll, new LinearLayout.LayoutParams(-1, 0, 1));

        TextView loading = text(list, "Loading recent tasks…", 14, NOTE, false);
        fetch(() -> client.tasks("tasks", true), listing -> {
            list.removeAllViews();
            JSONArray tasks = listing.optJSONArray("tasks");
            if (tasks == null || tasks.length() == 0) {
                text(list, "No tasks yet.", 14, NOTE, false);
                return;
            }
            for (int i = 0; i < Math.min(tasks.length(), 20); i++) {
                JSONObject item = tasks.getJSONObject(i);
                String id = EdgeClient.id(item);
                String label = item.optString("title", "Untitled task");
                if (item.optBoolean("pinned")) label = "Pinned · " + label;
                boolean current = conversation != null && id.equals(conversation.task);
                Button row = listAction(list, label, () -> {
                    drawer.dismiss();
                    showTask(id);
                });
                row.setBackground(actionSurface(current ? theme.surfaceAlt : 0, 0, 12));
                row.setMaxLines(1);
                row.setEllipsize(TextUtils.TruncateAt.END);
                row.setTextSize(14);
                row.setPadding(dp(12), dp(10), dp(12), dp(10));
            }
        }, null, drawer::isShowing, error -> loading.setText("Could not load tasks."));

        // Workspace switcher footer
        View divider = new View(this);
        divider.setBackgroundColor(BORDER);
        LinearLayout.LayoutParams divLp = new LinearLayout.LayoutParams(-1, Math.max(1, dp(1)));
        divLp.topMargin = dp(8);
        divLp.bottomMargin = dp(8);
        panel.addView(divider, divLp);

        Button ws = button(panel, client.isPersonal() ? "On this phone" : "Shared workspace", () -> {
            drawer.dismiss();
            showWorkspaceSheet();
        });
        ws.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
        buttonSurface(ws, theme.surfaceAlt, INK, 0);
        ws.setCompoundDrawablePadding(dp(10));
        ws.setCompoundDrawablesRelative(
            icon(client.isPersonal() ? R.drawable.ic_phone : R.drawable.ic_workspace, 18, ACTION),
            null, icon(R.drawable.ic_chevron_right, 16, theme.muted), null);

        drawer.setContentView(panel);
        drawer.show();
        Window window = drawer.getWindow();
        if (window != null) {
            window.setBackgroundDrawable(new ColorDrawable(0));
            int screenW = getResources().getDisplayMetrics().widthPixels;
            window.setLayout(Math.min(dp(320), (int) (screenW * 0.84f)), -1);
            window.setGravity(Gravity.START | Gravity.TOP);
        }
    }

    private ImageButton replySpeechButton(LinearLayout parent, Supplier<String> reply) {
        LinearLayout host = parent;
        if (parent.getOrientation() == LinearLayout.VERTICAL) {
            LinearLayout actions = new LinearLayout(this);
            actions.setGravity(Gravity.END);
            parent.addView(actions, new LinearLayout.LayoutParams(-1, -2));
            host = actions;
        }
        ImageButton read = iconButton(host, MobileSheet.t("朗读回复", "Read reply aloud"), R.drawable.ic_speaker, false, () -> { });
        read.setImageTintList(actionInk(NOTE));
        read.setTooltipText(MobileSheet.t("朗读回复", "Read reply aloud"));
        read.setOnClickListener(view -> replySpeech.toggle(read, spokenReply(reply.get())));
        return read;
    }

    private static String spokenReply(String reply) {
        return SOURCE_LINK.matcher(reply).replaceAll("$1");
    }

    private Drawable icon(int resource, int size, int color) {
        Drawable icon = getDrawable(resource).mutate();
        icon.setBounds(0, 0, dp(size), dp(size));
        icon.setTint(color);
        return icon;
    }

    private Button listAction(LinearLayout parent, String label, Runnable action) {
        Button view = quiet(parent, label, action);
        view.setTextColor(actionInk(INK));
        ((LinearLayout.LayoutParams) view.getLayoutParams()).bottomMargin = 0;
        return view;
    }

    private GradientDrawable surface(int color, int radius, int border) {
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(color);
        shape.setCornerRadius(dp(radius));
        if (border != 0) shape.setStroke(dp(1), border);
        return shape;
    }

    private EditText input(String label, int type) {
        return input(page, label, type);
    }

    private EditText input(LinearLayout parent, String label, int type) {
        TextView title = text(parent, label, 15, INK, true);
        EditText view = new EditText(this);
        view.setId(View.generateViewId());
        title.setLabelFor(view.getId());
        view.setInputType(type);
        view.setMinHeight(dp(48));
        view.setTextColor(INK);
        view.setBackgroundTintList(ColorStateList.valueOf(ACTION));
        parent.addView(view);
        return view;
    }

    private void message(String text) {
        if (status == null) return;
        status.setText(text);
        status.setVisibility(text.isEmpty() ? View.GONE : View.VISIBLE);
    }

    private interface Task<T> { T run() throws Exception; }
    private interface Outcome<T> { void done(T value) throws Exception; }

    private <T> void fetch(Task<T> task, Outcome<T> outcome, Runnable finish) {
        fetch(task, outcome, finish, () -> true);
    }

    private <T> void fetch(Task<T> task, Outcome<T> outcome, Runnable finish, BooleanSupplier current) {
        fetch(task, outcome, finish, current, this::report);
    }

    private <T> void fetch(Task<T> task, Outcome<T> outcome, Runnable finish, BooleanSupplier current,
                           Consumer<Exception> failed) {
        int view = viewId;
        net.execute(() -> {
            try {
                T value = task.run();
                main.post(() -> {
                    if (viewId != view || isDestroyed()) return;
                    try { if (current.getAsBoolean()) outcome.done(value); }
                    catch (Exception error) { failed.accept(error); }
                    finally { if (finish != null) finish.run(); }
                });
            } catch (Exception error) {
                main.post(() -> {
                    if (viewId != view || isDestroyed()) return;
                    if (current.getAsBoolean()) failed.accept(error);
                    if (finish != null) finish.run();
                });
            }
        });
    }

    private void report(Exception error) {
        if (error instanceof EdgeClient.Failure && ((EdgeClient.Failure) error).status == 401) {
            if (edge != null && edge.isPersonal()) {
                message("Could not authorize the on-device workspace. Reopen Mocon to try again.");
                return;
            }
            local.stop();
            workerAlias = null;
            TaskPush.forget(this);
            EdgeClient.forget(this);
            closeEdge();
            clearPendingSubmission();
            showPairing();
            message("Access expired or was revoked. Pair this phone again.");
            return;
        }
        String reason = error.getMessage();
        message(reason == null || reason.isEmpty() ? "Could not reach the home node." : reason);
    }

    private static final class SessionWatch {
        final String task;
        final Task<JSONObject> read;
        final Outcome<JSONObject> render;
        Button refresh;
        String generation;
        long after;
        boolean busy;
        boolean paged;
        boolean changed;
        boolean reset;

        SessionWatch(String task, Task<JSONObject> read, Outcome<JSONObject> render) {
            this.task = task;
            this.read = read;
            this.render = render;
        }
    }

    private SessionWatch watchSession(String task, Task<JSONObject> read, Outcome<JSONObject> render) {
        SessionWatch watch = new SessionWatch(task, read, render);
        sessionWatch = watch;
        watch.refresh = button(page, "Refresh shared history", () -> reloadSession(watch, true));
        watch.refresh.setVisibility(View.GONE);
        return watch;
    }

    private void reloadSession(SessionWatch watch, boolean showProgress) {
        if (watch != sessionWatch || watch.busy) return;
        watch.busy = true;
        if (showProgress) message(watch.task == null ? "Loading tasks…" : "Loading session…");
        fetch(watch.read, snapshot -> {
            if (!showProgress && watch.paged && !watch.reset) {
                showSessionChanges(watch);
                scheduleSessionSync(5000);
                return;
            }
            message("");
            watch.render.done(snapshot);
            JSONObject cursor = snapshot.optJSONObject("sync_cursor");
            watch.generation = cursor == null ? null : EdgeClient.id(cursor, "generation");
            watch.after = cursor == null ? 0 : cursor.getLong("next_after_seq");
            watch.paged = false;
            watch.changed = false;
            watch.reset = false;
            watch.refresh.setVisibility(View.GONE);
            scheduleSessionSync(5000);
        }, () -> watch.busy = false, () -> watch == sessionWatch, error -> {
            if (error instanceof EdgeClient.Failure && ((EdgeClient.Failure) error).status == 404 && watch.task != null) {
                showTasks();
            } else {
                if (showProgress || sessionUnauthorized(error)) report(error);
                if (watch.generation == null) watch.reset = true;
                scheduleSessionSync(10000);
            }
        });
    }

    private void scheduleSessionSync(long delay) {
        main.removeCallbacks(refreshSharedHistory);
        if (foreground && sessionWatch != null && (sessionWatch.generation != null || sessionWatch.reset)) {
            main.postDelayed(refreshSharedHistory, delay);
        }
    }

    private static boolean sessionUnauthorized(Exception error) {
        return error instanceof EdgeClient.Failure && ((EdgeClient.Failure) error).status == 401;
    }

    private void showSessionChanges(SessionWatch watch) {
        if (watch.refresh.getVisibility() == View.VISIBLE) return;
        // ponytail: preserve loaded older pages until the user chooses to refresh.
        watch.refresh.setVisibility(View.VISIBLE);
        message("Shared history changed. Refresh to see updates.");
    }

    private void syncSharedHistory() {
        SessionWatch watch = sessionWatch;
        if (!foreground || watch == null || (watch.generation == null && !watch.reset)) return;
        if (watch.busy || !hasWindowFocus()) {
            scheduleSessionSync(5000);
            return;
        }
        if (watch.reset || (watch.changed && !watch.paged)) {
            reloadSession(watch, false);
            return;
        }
        EdgeClient client = edge;
        String path = "sync?generation=" + watch.generation + "&after_seq=" + watch.after;
        watch.busy = true;
        fetch(() -> client.get(path), result -> {
            JSONArray changes = result.getJSONArray("changes");
            for (int i = 0; i < changes.length(); i++) {
                JSONObject change = changes.getJSONObject(i);
                if (watch.task == null ? change.isNull("run_id") : watch.task.equals(change.getString("task_id"))) {
                    watch.changed = true;
                    watch.reset |= watch.task != null && change.isNull("run_id") && change.optBoolean("deleted");
                }
            }
            watch.after = result.getLong("next_after_seq");
            if (watch.changed && watch.paged) showSessionChanges(watch);
            scheduleSessionSync(watch.reset || (watch.changed && !watch.paged) || result.optBoolean("has_more") ? 0 : 5000);
        }, () -> watch.busy = false, () -> watch == sessionWatch && foreground, error -> {
            if (sessionUnauthorized(error)) {
                report(error);
                return;
            }
            watch.reset = error instanceof EdgeClient.Failure && ((EdgeClient.Failure) error).status == 409;
            scheduleSessionSync(watch.reset ? 0 : 10000);
        });
    }

    private void closeEdge() {
        workerNames.clear();
        if (projectDialog != null) projectDialog.dismiss();
        if (edge != null) edge.close();
        edge = null;
        taskFilter = TaskFilter.CURRENT;
    }

    private void openPersonal(boolean newTask, boolean selected) {
        boolean stayOnTasks = !newTask && "tasks".equals(currentScreen) && refreshTasksInPlace != null;
        if (!stayOnTasks && edge == null) {
            screen("personal-loading", "Mocon");
            message(MobileSheet.t("正在打开端侧工作区…", "Opening your on-device workspace…"));
        }
        fetch(local::personalWorkspace, next -> {
            if (selected || !EdgeClient.hasSavedPairing(this)) EdgeClient.selectWorkspace(this, true);
            switchWorkspace(next);
            if (newTask) showConversation(null);
            else if ("tasks".equals(currentScreen) && refreshTasksInPlace != null) refreshTasksInPlace.run();
            else showTasks();
        }, null, () -> true, error -> {
            if (edge != null) showTasks();
            else showPairing();
            message(error.getMessage() == null
                ? MobileSheet.t("无法打开端侧工作区。", "Could not open the on-device workspace.")
                : error.getMessage());
        });
    }

    private void openShared() {
        try {
            EdgeClient saved = EdgeClient.restore(this);
            if (saved == null) showPairing();
            else {
                EdgeClient.selectWorkspace(this, false);
                switchWorkspace(saved);
                if ("tasks".equals(currentScreen) && refreshTasksInPlace != null) refreshTasksInPlace.run();
                else showTasks();
            }
        } catch (Exception error) { report(error); }
    }

    private void switchWorkspace(EdgeClient next) {
        workerAlias = null;
        local.stop();
        if (edge != next) closeEdge();
        edge = next;
        clearPendingSubmission();
    }

    private void showWorkspaceChoices(View anchor) {
        showWorkspaceSheet();
    }

    private Button modePhonePill;
    private Button modeComputerPill;

    private void addWorkspaceModeBar(LinearLayout parent, boolean connectTabSelected) {
        addWorkspaceModeBar(parent, connectTabSelected, false);
    }

    private void addWorkspaceModeBar(LinearLayout parent, boolean connectTabSelected, boolean inHeader) {
        boolean paired = EdgeClient.hasSavedPairing(this);
        boolean personalActive = !connectTabSelected && edge != null && edge.isPersonal();
        boolean computerActive = connectTabSelected || (edge != null && !edge.isPersonal());

        LinearLayout strip = new LinearLayout(this);
        strip.setOrientation(LinearLayout.HORIZONTAL);
        strip.setGravity(Gravity.CENTER_VERTICAL);
        if (inHeader) {
            strip.setBackground(theme.rounded(this, theme.surfaceAlt, 20, theme.border));
            strip.setPadding(dp(3), dp(3), dp(3), dp(3));
            LinearLayout centerWrap = new LinearLayout(this);
            centerWrap.setOrientation(LinearLayout.HORIZONTAL);
            centerWrap.setGravity(Gravity.CENTER);
            centerWrap.addView(strip, new LinearLayout.LayoutParams(-2, -2));
            parent.addView(centerWrap, new LinearLayout.LayoutParams(0, -2, 1));
        } else {
            LinearLayout.LayoutParams stripLp = new LinearLayout.LayoutParams(-1, -2);
            stripLp.topMargin = dp(8);
            stripLp.bottomMargin = dp(6);
            parent.addView(strip, stripLp);
        }

        Button phonePill = quiet(strip, MobileSheet.t("手机本地", "On this phone"), () -> {
            if (edge == null || !edge.isPersonal() || connectTabSelected) openPersonal(false, true);
        });
        styleModePill(phonePill, R.drawable.ic_phone, personalActive, inHeader);
        modePhonePill = phonePill;

        String computerLabel = paired && !connectTabSelected
            ? MobileSheet.t("我的电脑", "Shared computer")
            : MobileSheet.t("连接电脑", "Connect computer");
        Button computerPill = quiet(strip, computerLabel, () -> {
            if (connectTabSelected) return;
            boolean hasPairing = EdgeClient.hasSavedPairing(this);
            if (hasPairing) {
                if (edge == null || edge.isPersonal()) openShared();
                else showWorkspaceSheet();
            } else {
                showPairing();
            }
        });
        LinearLayout.LayoutParams compLp = new LinearLayout.LayoutParams(-2, -2);
        compLp.setMarginStart(dp(inHeader ? 2 : 6));
        computerPill.setLayoutParams(compLp);
        styleModePill(computerPill, R.drawable.ic_connect_computer, computerActive, inHeader);
        modeComputerPill = computerPill;
    }

    private void styleModePill(Button pill, int iconRes, boolean selected, boolean compact) {
        pill.setTextSize(compact ? 12.5f : 14);
        int minH = dp(compact ? 32 : 38);
        pill.setMinHeight(minH);
        pill.setMinimumHeight(minH);
        pill.setPadding(dp(compact ? 10 : 14), dp(compact ? 5 : 7), dp(compact ? 11 : 16), dp(compact ? 5 : 7));
        pill.setTypeface(Typeface.create("sans-serif-medium", selected ? Typeface.BOLD : Typeface.NORMAL));
        pill.setTextColor(actionInk(selected ? INK : theme.muted));
        int bg = compact
            ? (selected ? theme.surface : 0)
            : (selected ? theme.surfaceAlt : 0);
        pill.setBackground(actionSurface(bg, 0, compact ? 16 : 20));
        pill.setCompoundDrawablePadding(dp(compact ? 4 : 7));
        pill.setCompoundDrawablesRelative(icon(iconRes, compact ? 15 : 17, selected ? INK : theme.muted), null, null, null);
    }

    private void showPairing() {
        boolean switching = EdgeClient.hasSavedPairing(this);
        screen("pair", "Mocon", "Back", () -> {
            if (edge == null) openPersonal(true, false);
            else showTasks();
        });
        if (headingTitle != null) {
            headingTitle.setGravity(Gravity.CENTER);
            headingTitle.setTextSize(17);
        }
        // Keep header symmetric with a placeholder or close action on the right
        ImageButton rightPlaceholder = floatingCircleButton("Back", R.drawable.ic_close, () -> {
            if (edge == null) openPersonal(true, false);
            else showTasks();
        });
        headingBar.addView(rightPlaceholder, new LinearLayout.LayoutParams(dp(40), dp(40)));

        addWorkspaceModeBar(page, true);

        // Hybrid Codex + DeepSeek Harness layout: airy upper hero + thumb-zone bottom pill stack
        LinearLayout hero = new LinearLayout(this);
        hero.setOrientation(LinearLayout.VERTICAL);
        hero.setGravity(Gravity.CENTER);
        hero.setPadding(dp(16), dp(24), dp(16), dp(20));
        page.addView(hero, new LinearLayout.LayoutParams(-1, 0, 1));

        ImageView computerIcon = new ImageView(this);
        computerIcon.setImageDrawable(icon(R.drawable.ic_connect_computer, 50, INK));
        computerIcon.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        LinearLayout.LayoutParams iconLp = new LinearLayout.LayoutParams(dp(54), dp(54));
        iconLp.bottomMargin = dp(14);
        hero.addView(computerIcon, iconLp);

        TextView titleView = text(hero, switching ? "Switch paired computer" : "Connect to your computer", 20, INK, true);
        titleView.setGravity(Gravity.CENTER);
        titleView.setPadding(0, dp(2), 0, dp(6));

        TextView subtitle = text(hero,
            "Open Mocon on your computer to pair over Wi-Fi, QR code, or pairing code.",
            14, NOTE, false);
        subtitle.setGravity(Gravity.CENTER);
        subtitle.setLineSpacing(dp(3), 1f);
        subtitle.setMaxWidth(dp(290));
        subtitle.setPadding(0, dp(2), 0, dp(14));

        List<String> preCached = EdgeClient.cachedHubsSnapshot();
        Button lanReadyChip = button(hero,
            preCached.isEmpty()
                ? "Scanning Wi-Fi for your computer…"
                : "● " + EdgeClient.shortHubHostLabel(preCached.get(0)) + " · Tap to connect",
            this::startZeroUrlPeerKnock);
        lanReadyChip.setTextSize(13);
        lanReadyChip.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
        lanReadyChip.setBackgroundTintList(null);
        lanReadyChip.setBackground(actionSurface(
            preCached.isEmpty() ? theme.surfaceAlt : theme.accentSoft,
            preCached.isEmpty() ? theme.border : theme.accent, 20));
        lanReadyChip.setTextColor(preCached.isEmpty() ? NOTE : ACTION);
        lanReadyChip.setPadding(dp(16), dp(8), dp(16), dp(8));
        lanReadyChip.setMinHeight(dp(36));
        lanReadyChip.setMinimumHeight(dp(36));
        lanReadyChip.setEnabled(!preCached.isEmpty());
        LinearLayout.LayoutParams chipLp = new LinearLayout.LayoutParams(-2, -2);
        chipLp.topMargin = dp(4);
        lanReadyChip.setLayoutParams(chipLp);

        fetch(() -> EdgeClient.autoLocateByocHubs(getApplicationContext(), false), hubs -> {
            if (hubs == null || hubs.isEmpty()) {
                lanReadyChip.setText("No LAN computer found · Tap to rescan");
                lanReadyChip.setTextColor(NOTE);
                lanReadyChip.setBackground(actionSurface(theme.surfaceAlt, theme.border, 20));
                lanReadyChip.setEnabled(true);
                lanReadyChip.setOnClickListener(v -> {
                    lanReadyChip.setText("Scanning Wi-Fi…");
                    lanReadyChip.setEnabled(false);
                    fetch(() -> EdgeClient.autoLocateByocHubs(getApplicationContext(), true), refreshed -> {
                        if (refreshed == null || refreshed.isEmpty()) {
                            lanReadyChip.setText("No LAN computer found · Tap to rescan");
                            lanReadyChip.setEnabled(true);
                        } else {
                            lanReadyChip.setText("● " + EdgeClient.shortHubHostLabel(refreshed.get(0)) + " · Tap to connect");
                            lanReadyChip.setTextColor(ACTION);
                            lanReadyChip.setBackground(actionSurface(theme.accentSoft, theme.accent, 20));
                            lanReadyChip.setEnabled(true);
                            lanReadyChip.setOnClickListener(btn -> startZeroUrlPeerKnock());
                            startZeroUrlPeerKnock();
                        }
                    }, null, () -> "pair".equals(currentScreen), ignored -> lanReadyChip.setEnabled(true));
                });
            } else {
                String label = hubs.size() == 1
                    ? "● " + EdgeClient.shortHubHostLabel(hubs.get(0)) + " · Tap to connect"
                    : "● " + hubs.size() + " computers on Wi-Fi · Tap to connect";
                lanReadyChip.setText(label);
                lanReadyChip.setTextColor(ACTION);
                lanReadyChip.setBackground(actionSurface(theme.accentSoft, theme.accent, 20));
                lanReadyChip.setEnabled(true);
                lanReadyChip.setOnClickListener(v -> startZeroUrlPeerKnock());
            }
        }, null, () -> "pair".equals(currentScreen), ignored -> { });

        LinearLayout actionStack = new LinearLayout(this);
        actionStack.setOrientation(LinearLayout.VERTICAL);
        actionStack.setGravity(Gravity.CENTER_HORIZONTAL);
        actionStack.setPadding(dp(4), dp(8), dp(4), dp(12));
        page.addView(actionStack, new LinearLayout.LayoutParams(-1, -2));

        Button scanBtn = button(actionStack, "Scan QR code", () ->
            startActivityForResult(new Intent(this, ScanInvitationActivity.class), SCAN_INVITE));
        scanBtn.setTextSize(15);
        scanBtn.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
        scanBtn.setBackgroundTintList(null);
        scanBtn.setBackground(actionSurface(theme.actionBg, 0, 26));
        scanBtn.setTextColor(actionInk(theme.actionInk));
        scanBtn.setMinHeight(dp(50));
        scanBtn.setMinimumHeight(dp(50));
        scanBtn.setPadding(dp(20), dp(12), dp(20), dp(12));
        scanBtn.setCompoundDrawablePadding(dp(10));
        scanBtn.setCompoundDrawablesRelative(icon(R.drawable.ic_qr_scan, 19, theme.actionInk), null, null, null);
        LinearLayout.LayoutParams scanLp = new LinearLayout.LayoutParams(-1, -2);
        scanLp.bottomMargin = dp(10);
        scanBtn.setLayoutParams(scanLp);

        Button codeBtn = button(actionStack, "Pair with 6-digit code", this::showShortCodePairingDialog);
        codeBtn.setTextSize(15);
        codeBtn.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        codeBtn.setBackgroundTintList(null);
        codeBtn.setBackground(actionSurface(theme.surface, theme.border, 26));
        codeBtn.setTextColor(actionInk(INK));
        codeBtn.setMinHeight(dp(50));
        codeBtn.setMinimumHeight(dp(50));
        codeBtn.setPadding(dp(20), dp(12), dp(20), dp(12));
        codeBtn.setCompoundDrawablePadding(dp(10));
        codeBtn.setCompoundDrawablesRelative(icon(R.drawable.ic_lan_radar, 19, INK), null, null, null);
        LinearLayout.LayoutParams codeLp = new LinearLayout.LayoutParams(-1, -2);
        codeLp.bottomMargin = dp(10);
        codeBtn.setLayoutParams(codeLp);

        if (switching) {
            Button recentBtn = button(actionStack, "Recent connection", this::openShared);
            recentBtn.setTextSize(15);
            recentBtn.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
            recentBtn.setBackgroundTintList(null);
            recentBtn.setBackground(actionSurface(theme.surface, theme.border, 26));
            recentBtn.setTextColor(actionInk(INK));
            recentBtn.setMinHeight(dp(50));
            recentBtn.setMinimumHeight(dp(50));
            recentBtn.setPadding(dp(20), dp(12), dp(20), dp(12));
            recentBtn.setCompoundDrawablePadding(dp(10));
            recentBtn.setCompoundDrawablesRelative(icon(R.drawable.ic_recent_history, 19, INK), null, null, null);
            LinearLayout.LayoutParams recentLp = new LinearLayout.LayoutParams(-1, -2);
            recentLp.bottomMargin = dp(6);
            recentBtn.setLayoutParams(recentLp);
        }

        Button paste = quiet(actionStack, MobileSheet.t("手动输入配对链接", "Enter pairing link manually"), () -> {
            ClipboardManager clipboard = getSystemService(ClipboardManager.class);
            ClipData clip = clipboard == null ? null : clipboard.getPrimaryClip();
            CharSequence value = clip != null && clip.getItemCount() > 0 ? clip.getItemAt(0).getText() : null;
            if (value != null && value.toString().trim().startsWith("mocon://pair?")) {
                openInvitation(value.toString(), true);
                return;
            }
            final Dialog[] sheetRef = new Dialog[1];
            sheetRef[0] = MobileSheet.show(this, theme,
                MobileSheet.t("输入配对链接", "Enter pairing link"),
                MobileSheet.t("粘贴电脑端复制的 mocon://pair? 链接", "Paste the mocon://pair? link copied from your computer"),
                false, body -> {
                    EditText link = new EditText(this);
                    link.setHint("mocon://pair…");
                    link.setHintTextColor(theme.muted);
                    link.setTextColor(INK);
                    link.setTextSize(14);
                    link.setSingleLine(true);
                    link.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
                    link.setBackground(actionSurface(theme.surfaceAlt, theme.border, 16));
                    link.setPadding(dp(14), dp(12), dp(14), dp(12));
                    LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
                    lp.bottomMargin = dp(12);
                    body.addView(link, lp);
                    primary(body, MobileSheet.t("连接", "Connect"), () -> {
                        String raw = link.getText().toString().trim();
                        if (raw.isEmpty()) return;
                        if (sheetRef[0] != null) sheetRef[0].dismiss();
                        openInvitation(raw, true);
                    });
                    MobileSheet.showKeyboard(this, link);
                });
        });
        paste.setGravity(Gravity.CENTER);
        paste.setTextColor(actionInk(NOTE));
        paste.setTextSize(13);
        paste.setLayoutParams(new LinearLayout.LayoutParams(-2, -2));
    }

    private void openInvitation(String text, boolean initiatedInApp) {
        if ("pairing".equals(currentScreen)) return;
        try {
            EdgeClient.Invitation invite = EdgeClient.invitation(text);
            // An explicit in-app join authorizes first pairing. External links and switches ask again.
            boolean switching = EdgeClient.hasSavedPairing(this);
            if (initiatedInApp && !switching) {
                connectInvitation(invite);
                return;
            }
            LinearLayout details = new LinearLayout(this);
            details.setOrientation(LinearLayout.VERTICAL);
            details.setPadding(dp(24), 0, dp(24), 0);
            String address = Uri.parse(invite.home).getAuthority();
            disclosure(details, "Connection details", expanded -> {
                if (expanded.getChildCount() != 0) return;
                TextView host = text(expanded, address, 15, NOTE, false);
                host.setTextIsSelectable(true);
            });
            new AlertDialog.Builder(this).setTitle(switching ? "Switch paired device?" : "Pair this phone?")
                .setMessage(switching ? "Mocon will reconnect to this workspace the next time you open the app."
                    : "Join a Mocon shared workspace with this invitation.")
                .setView(details)
                .setPositiveButton("Connect", (dialog, which) -> connectInvitation(invite))
                .setNegativeButton("Cancel", null).show();
        } catch (Exception error) { report(error); }
    }

    private void connectInvitation(EdgeClient.Invitation invite) {
        if ("pairing".equals(currentScreen)) return;
        screen("pairing", "Connecting to Mocon");
        page.addView(new android.widget.ProgressBar(this), new LinearLayout.LayoutParams(dp(32), dp(32)));
        String device = Build.MODEL.trim();
        String name = device.isEmpty() ? "Android phone" : device.substring(0, Math.min(device.length(), 64));
        fetch(() -> {
            EdgeClient paired = EdgeClient.pair(invite, name);
            paired.save(this, true);
            return paired;
        }, paired -> {
            TaskPush.forget(this);
            switchWorkspace(paired);
            showTasks();
        }, null, () -> true, error -> {
            showPairing();
            String reason = error.getMessage();
            message(reason == null || reason.isEmpty() ? "Pairing failed. Scan the current QR code to try again." : reason);
        });
    }

    private String localDeviceDisplayName() {
        String device = Build.MODEL == null ? "" : Build.MODEL.trim();
        return device.isEmpty() ? "Android phone" : device.substring(0, Math.min(device.length(), 64));
    }

    private void showShortCodePairingDialog() {
        List<String> cached = EdgeClient.cachedHubsSnapshot();
        String host = cached.isEmpty() ? "" : EdgeClient.shortHubHostLabel(cached.get(0));
        MobileSheet.showSixDigitPairingSheet(this, theme, host, code -> connectShortCode("", code));
    }

    private void connectShortCode(String manualOverride, String rawCode) {
        if ("pairing".equals(currentScreen)) return;
        screen("pairing", "Verifying 6-digit pairing code");
        page.addView(new android.widget.ProgressBar(this), new LinearLayout.LayoutParams(dp(32), dp(32)));
        String name = localDeviceDisplayName();
        android.content.Context appCtx = getApplicationContext();
        fetch(() -> {
            EdgeClient paired = EdgeClient.pairZeroUrlShortCode(appCtx, manualOverride, rawCode, name);
            paired.save(this, true);
            return paired;
        }, paired -> {
            TaskPush.forget(this);
            switchWorkspace(paired);
            showTasks();
        }, null, () -> true, error -> {
            showPairing();
            String reason = error.getMessage();
            message(reason == null || reason.isEmpty() ? "6-digit pairing failed. Check the code and try again." : reason);
        });
    }

    private void startZeroUrlPeerKnock() {
        List<String> cached = EdgeClient.cachedHubsSnapshot();
        if (cached.size() > 1) {
            String[] labels = new String[cached.size()];
            for (int i = 0; i < cached.size(); i++) labels[i] = EdgeClient.shortHubHostLabel(cached.get(i));
            new AlertDialog.Builder(this)
                .setTitle("Choose home node")
                .setItems(labels, (d, idx) -> beginPeerKnockWait(cached.get(idx)))
                .setNegativeButton("Cancel", null)
                .show();
            return;
        }
        beginPeerKnockWait("");
    }

    private void showManualKnockFallbackDialog(String previousReason) {
        LinearLayout form = new LinearLayout(this);
        form.setOrientation(LinearLayout.VERTICAL);
        form.setPadding(dp(20), dp(12), dp(20), dp(4));
        EditText hubInput = new EditText(this);
        hubInput.setHint("192.168.1.3:9443");
        hubInput.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        form.addView(hubInput);
        new AlertDialog.Builder(this)
            .setTitle("Specify home node address")
            .setMessage(previousReason)
            .setView(form)
            .setPositiveButton("Send knock", (d, which) -> beginPeerKnockWait(hubInput.getText().toString()))
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void beginPeerKnockWait(String manualOverride) {
        if ("pairing".equals(currentScreen)) return;
        screen("pairing", "Waiting for peer approval");
        TextView statusText = text(page, "Auto-locating home node & sending knock…", 16, INK, true);
        TextView phraseView = text(page, "", 24, ACTION, true);
        phraseView.setTypeface(Typeface.create("monospace", Typeface.BOLD));
        phraseView.setPadding(0, dp(14), 0, dp(14));
        Button cancel = quiet(page, "Cancel", this::showPairing);
        String name = localDeviceDisplayName();
        android.content.Context appCtx = getApplicationContext();
        final boolean[] cancelled = new boolean[]{false};
        cancel.setOnClickListener(v -> {
            cancelled[0] = true;
            showPairing();
        });

        fetch(() -> EdgeClient.submitZeroUrlPeerKnock(appCtx, manualOverride, name), session -> {
            statusText.setText("Confirm this phrase on your paired device and tap Approve:");
            phraseView.setText(session.visualPhrase);
            pollPeerKnockLoop(session, cancelled);
        }, null, () -> !cancelled[0] && "pairing".equals(currentScreen), error -> {
            showPairing();
            String reason = error.getMessage();
            if ((manualOverride == null || manualOverride.trim().isEmpty())
                && reason != null && reason.contains("No Mocon home node detected")) {
                showManualKnockFallbackDialog(reason);
            } else {
                message(reason == null || reason.isEmpty() ? "Could not send knock request." : reason);
            }
        });
    }

    private void pollPeerKnockLoop(EdgeClient.PendingKnock session, boolean[] cancelled) {
        if (cancelled[0] || !"pairing".equals(currentScreen)) return;
        main.postDelayed(() -> {
            if (cancelled[0] || !"pairing".equals(currentScreen)) return;
            fetch(() -> {
                EdgeClient paired = EdgeClient.pollPeerKnock(session);
                if (paired != null) paired.save(this, true);
                return paired;
            }, paired -> {
                if (paired == null) {
                    pollPeerKnockLoop(session, cancelled);
                    return;
                }
                TaskPush.forget(this);
                switchWorkspace(paired);
                showTasks();
            }, null, () -> !cancelled[0] && "pairing".equals(currentScreen), error -> {
                cancelled[0] = true;
                showPairing();
                String reason = error.getMessage();
                message(reason == null || reason.isEmpty() ? "Knock request was not approved." : reason);
            });
        }, 1500);
    }

    private void showTasks() {
        screen("tasks", "");
        if (headingTitle != null) headingTitle.setVisibility(View.GONE);
        ImageView brand = new ImageView(this);
        brand.setImageResource(R.drawable.ic_mocon_brand);
        brand.setContentDescription("Mocon");
        LinearLayout.LayoutParams brandSize = new LinearLayout.LayoutParams(dp(36), dp(36));
        brandSize.setMarginEnd(dp(6));
        headingBar.addView(brand, 0, brandSize);
        addWorkspaceModeBar(headingBar, false, true);
        final EdgeClient client = edge;
        if (taskSearchClient != client) {
            taskSearchClient = client;
            taskQuery = "";
        }
        String query = taskQuery;
        LinearLayout topCapsule = floatingCapsule(headingBar);
        capsuleIconButton(topCapsule, "Search", R.drawable.ic_search, () -> {
            if (openTaskSearchBar != null) openTaskSearchBar.run();
        });
        capsuleIconButton(topCapsule, "New task", R.drawable.ic_new_chat, () -> showConversation(null));

        LayoutTransition pageAnim = new LayoutTransition();
        pageAnim.setDuration(160);
        pageAnim.setAnimateParentHierarchy(false);
        page.setLayoutTransition(pageAnim);

        LinearLayout searchBar = new LinearLayout(this);
        searchBar.setOrientation(LinearLayout.HORIZONTAL);
        searchBar.setGravity(Gravity.CENTER_VERTICAL);
        searchBar.setBackground(actionSurface(theme.surface, theme.border, 22));
        searchBar.setPadding(dp(14), dp(4), dp(8), dp(4));
        searchBar.setMinimumHeight(dp(44));
        LinearLayout.LayoutParams searchBarLp = new LinearLayout.LayoutParams(-1, -2);
        searchBarLp.topMargin = dp(8);
        searchBarLp.bottomMargin = dp(4);
        searchBar.setVisibility(query.isEmpty() ? View.GONE : View.VISIBLE);
        page.addView(searchBar, searchBarLp);

        ImageView searchGlyph = new ImageView(this);
        searchGlyph.setImageDrawable(icon(R.drawable.ic_search, 18, NOTE));
        LinearLayout.LayoutParams sgLp = new LinearLayout.LayoutParams(dp(18), dp(18));
        sgLp.setMarginEnd(dp(10));
        searchBar.addView(searchGlyph, sgLp);

        EditText searchInput = new EditText(this);
        searchInput.setBackground(null);
        searchInput.setHint(MobileSheet.t("搜索任务、回复或文件…", "Search tasks, replies, or files…"));
        searchInput.setHintTextColor(theme.muted);
        searchInput.setTextColor(INK);
        searchInput.setTextSize(14);
        searchInput.setSingleLine(true);
        searchInput.setImeOptions(EditorInfo.IME_ACTION_SEARCH);
        searchInput.setPadding(0, dp(6), 0, dp(6));
        searchInput.setText(query);
        searchBar.addView(searchInput, new LinearLayout.LayoutParams(0, -2, 1));

        ImageButton clearSearchBtn = iconButton(searchBar, MobileSheet.t("清空或关闭搜索", "Clear or close search"), R.drawable.ic_close, false, () -> { });
        clearSearchBtn.setLayoutParams(new LinearLayout.LayoutParams(dp(34), dp(34)));
        clearSearchBtn.setPadding(dp(8), dp(8), dp(8), dp(8));

        TextView modeSub = text(page, client.isPersonal()
            ? MobileSheet.t("手机端侧隐私工作区 · 离线可用", "Private on-device workspace")
            : MobileSheet.t("已连接我的电脑 · 跨设备接力", "Connected to my computer"), 13, NOTE, false);
        modeSub.setPadding(dp(2), dp(8), 0, dp(10));
        Button create = button(page, MobileSheet.t("新对话", "New task"), () -> showConversation(null));
        create.setBackgroundTintList(null);
        create.setBackground(actionSurface(theme.actionBg, 0, 24));
        create.setTextColor(actionInk(theme.actionInk));
        create.setTextSize(15);
        create.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
        create.setCompoundDrawablePadding(dp(7));
        create.setCompoundDrawablesRelative(icon(R.drawable.ic_add, 17, theme.actionInk), null, null, null);
        photoInbox = new LinearLayout(this);
        photoInbox.setOrientation(LinearLayout.VERTICAL);
        photoInbox.setVisibility(client.isPersonal() ? View.GONE : View.VISIBLE);
        page.addView(photoInbox);
        if (!client.isPersonal() && foreground) loadPhotoRequests();
        LinearLayout toolbar = new LinearLayout(this);
        toolbar.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams toolbarSize = new LinearLayout.LayoutParams(-1, -2);
        toolbarSize.topMargin = dp(14);
        page.addView(toolbar, toolbarSize);
        Button filter = listAction(toolbar, taskFilter.displayLabel(), () -> { });
        filter.setPadding(dp(2), dp(8), dp(8), dp(8));
        filter.setCompoundDrawablePadding(dp(6));
        filter.setCompoundDrawablesRelative(null, null, icon(R.drawable.ic_down, 16, NOTE), null);
        filter.setContentDescription(taskFilter.displayLabel());
        filter.setOnClickListener(view -> {
            PopupMenu menu = new PopupMenu(this, view);
            for (TaskFilter choice : TaskFilter.values()) {
                menu.getMenu().add(choice.displayLabel()).setOnMenuItemClickListener(item -> {
                    if (taskFilter != choice) {
                        taskFilter = choice;
                        showTasks();
                    }
                    return true;
                });
            }
            menu.show();
        });
        Map<String, Runnable> tools = new LinkedHashMap<>();
        toolbar.addView(new View(this), new LinearLayout.LayoutParams(0, 0, 1));
        ImageButton actions = iconButton(toolbar, "Tools", R.drawable.ic_more, false, () -> { });
        actions.setOnClickListener(view -> {
            PopupMenu menu = new PopupMenu(this, view);
            for (Map.Entry<String, Runnable> tool : tools.entrySet()) {
                menu.getMenu().add(tool.getKey()).setOnMenuItemClickListener(item -> {
                    tool.getValue().run();
                    return true;
                });
            }
            menu.getMenu().add("Refresh tasks").setOnMenuItemClickListener(item -> {
                showTasks();
                return true;
            });
            menu.show();
        });
        LinearLayout tasks = new LinearLayout(this);
        tasks.setOrientation(LinearLayout.VERTICAL);
        LayoutTransition tasksAnim = new LayoutTransition();
        tasksAnim.setDuration(140);
        tasksAnim.setAnimateParentHierarchy(false);
        tasks.setLayoutTransition(tasksAnim);
        TaskFilter selected = taskFilter;
        TextView searchHeader = text(page, "", 15, INK, true);
        searchHeader.setPadding(0, dp(10), 0, dp(4));
        searchHeader.setVisibility(query.isEmpty() ? View.GONE : View.VISIBLE);
        if (!query.isEmpty()) searchHeader.setText("Search results for “" + query + "”");
        page.addView(tasks);

        Runnable[] searchDebounce = new Runnable[1];
        boolean[] suppressSearchWatcher = new boolean[1];
        Consumer<String> applyQuery = q -> {
            EdgeClient active = edge;
            String trimmed = q == null ? "" : q.trim();
            if (trimmed.codePointCount(0, trimmed.length()) > 128) {
                searchInput.setError(MobileSheet.t("最多输入 128 个字符。", "Up to 128 characters."));
                return;
            }
            taskQuery = trimmed;
            taskSearchClient = active;
            if (trimmed.isEmpty()) {
                searchHeader.setVisibility(View.GONE);
                SessionWatch watch = watchSession(null, () -> active.tasks(selected.path(null), selected == TaskFilter.CURRENT),
                    listing -> {
                        tasks.removeAllViews();
                        addTaskPage(active, selected, tasks, listing, true, "");
                    });
                reloadSession(watch, true);
            } else {
                sessionWatch = null;
                main.removeCallbacks(refreshSharedHistory);
                searchHeader.setText(MobileSheet.t("搜索结果：“" + trimmed + "”", "Search results for “" + trimmed + "”"));
                searchHeader.setVisibility(View.VISIBLE);
                fetch(() -> active.tasks(taskPath(selected, null, trimmed), selected == TaskFilter.CURRENT), listing -> {
                    tasks.removeAllViews();
                    addTaskPage(active, selected, tasks, listing, true, trimmed);
                }, null);
            }
        };

        refreshTasksInPlace = () -> {
            EdgeClient active = edge;
            if (active == null) return;
            boolean personal = active.isPersonal();
            boolean paired = EdgeClient.hasSavedPairing(this);
            if (modePhonePill != null) styleModePill(modePhonePill, R.drawable.ic_phone, personal, true);
            if (modeComputerPill != null) {
                modeComputerPill.setText(paired
                    ? MobileSheet.t("我的电脑", "Shared computer")
                    : MobileSheet.t("连接电脑", "Connect computer"));
                styleModePill(modeComputerPill, R.drawable.ic_connect_computer, !personal, true);
            }
            modeSub.setText(personal
                ? MobileSheet.t("手机端侧隐私工作区 · 离线可用", "Private on-device workspace")
                : MobileSheet.t("已连接我的电脑 · 跨设备接力", "Connected to my computer"));
            if (photoInbox != null) {
                photoInbox.removeAllViews();
                photoInbox.setVisibility(personal ? View.GONE : View.VISIBLE);
                if (!personal && foreground) loadPhotoRequests();
            }
            if (searchDebounce[0] != null) {
                main.removeCallbacks(searchDebounce[0]);
                searchDebounce[0] = null;
            }
            if (searchInput.getText().length() > 0) {
                suppressSearchWatcher[0] = true;
                searchInput.setText("");
                suppressSearchWatcher[0] = false;
            }
            searchBar.setVisibility(View.GONE);
            applyQuery.accept("");
        };

        searchInput.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) { }
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) { }
            @Override public void afterTextChanged(Editable s) {
                if (suppressSearchWatcher[0]) return;
                if (searchDebounce[0] != null) main.removeCallbacks(searchDebounce[0]);
                String next = s.toString();
                searchDebounce[0] = () -> applyQuery.accept(next);
                main.postDelayed(searchDebounce[0], 220);
            }
        });
        searchInput.setOnEditorActionListener((v, actionId, event) -> {
            if (actionId != EditorInfo.IME_ACTION_SEARCH) return false;
            if (searchDebounce[0] != null) main.removeCallbacks(searchDebounce[0]);
            applyQuery.accept(searchInput.getText().toString());
            hideKeyboard(searchInput);
            return true;
        });
        clearSearchBtn.setOnClickListener(v -> {
            if (searchDebounce[0] != null) main.removeCallbacks(searchDebounce[0]);
            if (searchInput.getText().length() > 0) {
                suppressSearchWatcher[0] = true;
                searchInput.setText("");
                suppressSearchWatcher[0] = false;
                applyQuery.accept("");
                searchInput.requestFocus();
            } else {
                hideKeyboard(searchInput);
                searchBar.setVisibility(View.GONE);
                if (!taskQuery.isEmpty()) applyQuery.accept("");
            }
        });
        openTaskSearchBar = () -> {
            if (searchBar.getVisibility() != View.VISIBLE) {
                searchBar.setVisibility(View.VISIBLE);
            }
            searchInput.requestFocus();
            searchInput.setSelection(searchInput.getText().length());
            searchInput.post(() -> showKeyboard(searchInput));
        };

        applyQuery.accept(query);
        fetch(() -> client.get("capabilities"), result -> {
            if (result.optBoolean("task_search")) tools.put("Search history", this::editTaskSearch);
            if (!client.isPersonal() && result.optBoolean("node_health")) {
                tools.put("Home node status", this::showNodeHealth);
            }
            if (result.optBoolean("workflow_run_history") && hasWorkflowHistory(result)) {
                tools.put("Workflow run history", () -> chooseWorkflowHistory(result));
            }
            if (result.optBoolean("skill_review_candidates")) {
                tools.put("Skill review candidates", () -> showSkillReviewCandidates(null));
            }
            if (result.optBoolean("artifact_library")) tools.put("Delivered files", () -> showArtifacts("", null));
            if (result.optBoolean("notification_inbox")) {
                tools.put("Notifications", () -> showNotifications(null, result, false));
            }
            if (result.optBoolean("paired_knowledge_pages")) {
                boolean reviewIssues = result.optBoolean("knowledge_review_issues");
                tools.put("Knowledge", () -> showKnowledge("", null, reviewIssues, false));
            }
            if (result.optBoolean("paired_library_search")) {
                JSONArray workflows = result.getJSONArray("workflows");
                boolean canSearchRelated = false;
                for (int i = 0; i < workflows.length(); i++) {
                    canSearchRelated |= workflows.getJSONObject(i).optBoolean("library_semantic");
                }
                boolean related = canSearchRelated;
                tools.put("Local library", () -> showLibrary(result, related, null, null, "", false));
            }
            if (result.optBoolean("paired_workflow_memory")) {
                boolean candidates = result.optBoolean("workflow_memory_candidates");
                tools.put("Workflow memory", () -> showMemories(null, candidates));
            }
            if (result.optBoolean("paired_schedules")) {
                tools.put("Plans", () -> showSchedules(null, result.optBoolean("schedule_reminders"),
                    result.optBoolean("calendar_schedule_preview")));
            }
        }, null, () -> true, error -> {
            if (error instanceof EdgeClient.Failure && ((EdgeClient.Failure) error).status == 401) report(error);
        });
    }

    private boolean hasWorkflowHistory(JSONObject capabilities) {
        JSONArray workflows = capabilities.optJSONArray("workflows");
        if (workflows == null) return false;
        for (int i = 0; i < workflows.length(); i++) {
            if (validWorkflowHistoryId(workflows.optJSONObject(i))) return true;
        }
        return false;
    }

    private static boolean validWorkflowHistoryId(JSONObject workflow) {
        if (workflow == null) return false;
        String id = workflow.optString("id", "");
        return id.matches("[a-z0-9-]{1,48}");
    }

    private void chooseWorkflowHistory(JSONObject capabilities) {
        JSONArray workflows = capabilities.optJSONArray("workflows");
        if (workflows == null) return;
        List<String> ids = new ArrayList<>();
        List<String> labels = new ArrayList<>();
        for (int i = 0; i < workflows.length(); i++) {
            JSONObject workflow = workflows.optJSONObject(i);
            if (!validWorkflowHistoryId(workflow)) continue;
            String id = workflow.optString("id");
            ids.add(id);
            labels.add(workflow.optString("title", id));
        }
        if (ids.isEmpty()) return;
        new AlertDialog.Builder(this)
            .setTitle("Choose workflow run history")
            .setSingleChoiceItems(labels.toArray(new String[0]), -1, (dialog, index) -> {
                dialog.dismiss();
                showWorkflowRuns(ids.get(index), labels.get(index), null, false, this::showTasks);
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void showWorkflowRuns(String workflow, String title, String before,
                                  boolean failuresOnly, Runnable back) {
        screen("workflow-runs", title, "Back to tasks", back);
        pageBack = back;
        EdgeClient client = edge;
        message("Loading workflow runs…");
        StringBuilder path = new StringBuilder("workflows/")
            .append(workflow).append("/runs");
        String separator = "?";
        if (before != null) {
            path.append(separator).append("before=").append(Uri.encode(before));
            separator = "&";
        }
        if (failuresOnly) path.append(separator).append("failures_only=true");
        fetch(() -> client.get(path.toString()), result -> {
            message("");
            CheckBox filter = new CheckBox(this);
            filter.setText("Only failed runs");
            filter.setTextColor(INK);
            filter.setMinHeight(dp(48));
            filter.setChecked(failuresOnly);
            filter.setOnCheckedChangeListener((button, checked) ->
                showWorkflowRuns(workflow, title, null, checked, back));
            page.addView(filter);
            if (before != null) button(page, "Latest runs",
                () -> showWorkflowRuns(workflow, title, null, failuresOnly, back));
            JSONArray runs = result.getJSONArray("runs");
            if (runs.length() == 0) {
                text(page, failuresOnly ? "No failed runs on this page." : "No runs on this page.",
                    17, NOTE, false);
            }
            for (int i = 0; i < runs.length(); i++) {
                JSONObject run = runs.getJSONObject(i);
                String runId = run.getString("run_id");
                String status = run.optString("status", "unknown").replace('_', ' ');
                String retry = run.optBoolean("retry") ? " · Retry" : "";
                String model = run.optString("model");
                String trigger = run.optString("trigger");
                if ("scheduled".equals(trigger)) trigger = "Scheduled";
                else if ("webhook".equals(trigger)) trigger = "Webhook";
                else if ("file_change".equals(trigger)) trigger = "File";
                else if ("manual".equals(trigger)) trigger = "Manual";
                String date = run.isNull("started_at") ? "" : " · " + DateUtils.formatDateTime(this,
                    run.getLong("started_at") * 1000, DateUtils.FORMAT_SHOW_DATE | DateUtils.FORMAT_SHOW_TIME);
                long durationMs = run.optLong("duration_ms", -1);
                String duration = durationMs < 0 ? "" : " · " + (durationMs < 1000 ? durationMs + " ms"
                    : String.format(Locale.getDefault(), "%.1f s", durationMs / 1000.0));
                String label = run.optString("task_title", "Task") + " · " + status
                    + (trigger.isEmpty() ? "" : " · " + trigger) + retry + date + duration;
                if (!model.isEmpty()) label += " · " + model;
                button(page, label, () -> showRun(runId, "Back to run history",
                    () -> showWorkflowRuns(workflow, title, before, failuresOnly, back)));
            }
            if (!result.isNull("next_before")) {
                String cursor = result.getString("next_before");
                button(page, "Older runs", () -> showWorkflowRuns(workflow, title, cursor,
                    failuresOnly, back));
            }
        }, null);
    }

    private void showSkillReviewCandidates(String before) {
        screen("skill-review-candidates", "Skill review candidates", "Back to tasks", this::showTasks);
        EdgeClient client = edge;
        message("Loading review candidates…");
        String path = "skill-review/candidates" + (before == null ? "" : "?before=" + Uri.encode(before));
        fetch(() -> client.get(path), result -> {
            message("");
            JSONArray candidates = result.getJSONArray("candidates");
            if (candidates.length() == 0) {
                text(page, "No review candidates yet.", 17, NOTE, false);
            }
            for (int i = 0; i < candidates.length(); i++) {
                JSONObject candidate = candidates.getJSONObject(i);
                String label = candidate.optString("skill", "Skill") + " · "
                    + candidate.optString("revision", "").substring(0,
                        Math.min(8, candidate.optString("revision", "").length()));
                text(page, label, 16, INK, true);
                addSkillReviewRun(page, candidate.optJSONObject("source"), "Failed run");
                addSkillReviewRun(page, candidate.optJSONObject("comparison"), "Completed comparison");
            }
            if (!result.isNull("next_before")) {
                button(page, "Older candidates", () -> showSkillReviewCandidates(
                    result.optString("next_before")));
            }
        }, null);
    }

    private void addSkillReviewRun(LinearLayout parent, JSONObject run, String label) throws JSONException {
        if (run == null || run.isNull("run_id")) return;
        String id = run.getString("run_id");
        button(parent, label + " · " + run.optString("task_title", "Task"),
            () -> showRun(id, "Back to review candidates", () -> showSkillReviewCandidates(null)));
    }

    private void showNodeHealth() {
        screen("node-health", "Home node status", "Back to tasks", this::showTasks);
        EdgeClient client = edge;
        Button refresh = button(page, "Refresh", this::showNodeHealth);
        refresh.setEnabled(false);
        message("Reading home node status…");
        fetch(() -> client.get("node-health"), result -> {
            String execution;
            switch (result.getString("execution")) {
                case "idle":
                    execution = "Ready for new tasks";
                    break;
                case "running":
                    execution = "Running a task";
                    break;
                case "pending_save":
                    execution = "Waiting to save the last task";
                    break;
                default:
                    execution = "Unknown execution state";
            }
            message("");
            text(page, execution, 18, INK, true);
            text(page, "Uptime " + DateUtils.formatElapsedTime(result.getLong("uptime_seconds")), 15, NOTE, false);
            long queued = result.getLong("queued_runs");
            if (!result.isNull("queue_limit")) {
                text(page, "Queued tasks " + queued + " / " + result.getLong("queue_limit"), 15, NOTE, false);
            } else if (queued > 0) {
                text(page, "Queue paused · " + queued + " waiting", 15, NOTE, false);
            }
            text(page, result.getBoolean("default_chat_configured")
                ? "Default chat model configured" : "Check the default chat model and credentials", 15, NOTE, false);
            long available = result.optLong("data_available_bytes", -1);
            if (available >= 0) {
                text(page, "Data volume available " + Formatter.formatFileSize(this, available), 15, NOTE, false);
            }
            long resident = result.optLong("process_resident_bytes", -1);
            if (resident >= 0) {
                text(page, "Node process memory " + Formatter.formatFileSize(this, resident), 15, NOTE, false);
            }
            JSONArray samples = result.optJSONArray("recent_samples");
            if (samples != null) {
                long uptime = result.getLong("uptime_seconds");
                disclosure(page, "Process resources · last 10 minutes", expanded -> {
                    if (expanded.getChildCount() != 0) return;
                    if (samples.length() == 0) {
                        text(expanded, "Waiting for the first sample. Refresh to check again.", 15, NOTE, false);
                    }
                    boolean hasCpu = false;
                    for (int index = samples.length() - 1; index >= 0; index--) {
                        JSONObject sample = samples.optJSONObject(index);
                        if (sample == null) continue;
                        long age = Math.max(0, uptime - sample.optLong("uptime_seconds", uptime));
                        String row = DateUtils.formatElapsedTime(age) + " ago";
                        double cpu = sample.optDouble("process_cpu_percent");
                        if (Double.isFinite(cpu)) {
                            row += String.format(Locale.getDefault(), " · CPU %.1f%%", cpu);
                            hasCpu = true;
                        }
                        long bytes = sample.optLong("process_resident_bytes", -1);
                        if (bytes >= 0) row += " · Memory " + Formatter.formatFileSize(this, bytes);
                        text(expanded, row, 15, NOTE, false);
                    }
                    if (hasCpu) text(expanded, "100% CPU equals one logical core.", 15, NOTE, false);
                });
            }
        }, () -> refresh.setEnabled(true));
    }

    private LinearLayout settingsCard(String heading) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(dp(16), dp(14), dp(16), dp(12));
        card.setBackground(theme.rounded(this, theme.surface, 18, BORDER));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
        lp.topMargin = dp(12);
        page.addView(card, lp);
        if (heading != null && !heading.isEmpty()) {
            TextView title = text(card, heading, 14, theme.muted, true);
            title.setPadding(0, 0, 0, dp(6));
        }
        return card;
    }

    private void showSettings() {
        screen("settings", MobileSheet.t("我的", "Me"), MobileSheet.t("返回任务", "Back to tasks"), this::showTasks);
        EdgeClient client = edge;

        // Profile / Workspace summary card
        LinearLayout profile = settingsCard(null);
        LinearLayout profileRow = new LinearLayout(this);
        profileRow.setGravity(Gravity.CENTER_VERTICAL);
        profile.addView(profileRow, new LinearLayout.LayoutParams(-1, -2));
        ImageView mark = new ImageView(this);
        mark.setImageResource(R.drawable.ic_mocon_brand);
        LinearLayout.LayoutParams markLp = new LinearLayout.LayoutParams(dp(44), dp(44));
        markLp.setMarginEnd(dp(12));
        profileRow.addView(mark, markLp);
        LinearLayout meta = new LinearLayout(this);
        meta.setOrientation(LinearLayout.VERTICAL);
        profileRow.addView(meta, new LinearLayout.LayoutParams(0, -2, 1));
        TextView wsTitle = text(meta, client.isPersonal()
            ? MobileSheet.t("手机本地", "On this phone")
            : MobileSheet.t("我的电脑", "Shared workspace"), 16, INK, true);
        wsTitle.setPadding(0, 0, 0, dp(2));
        TextView wsSub = text(meta, client.isPersonal()
            ? MobileSheet.t("本地隐私会话", "Private local sessions")
            : MobileSheet.t("已连接电脑端工作区", "Connected to my computer"), 13, NOTE, false);
        wsSub.setPadding(0, 0, 0, 0);
        Button switchBtn = button(profileRow, MobileSheet.t("切换", "Switch"), this::showWorkspaceSheet);
        buttonSurface(switchBtn, theme.surfaceAlt, INK, 0);
        switchBtn.setTextSize(13);
        switchBtn.setMinHeight(dp(36));
        switchBtn.setMinimumHeight(dp(36));
        switchBtn.setPadding(dp(12), dp(6), dp(12), dp(6));

        // Appearance card (System / Light / Dark)
        LinearLayout appearance = settingsCard(MobileSheet.t("外观", "Appearance"));
        LinearLayout themeRow = new LinearLayout(this);
        themeRow.setOrientation(LinearLayout.HORIZONTAL);
        appearance.addView(themeRow, new LinearLayout.LayoutParams(-1, -2));
        String[][] modes = {
            {MobileTheme.MODE_SYSTEM, MobileSheet.t("跟随系统", "System")},
            {MobileTheme.MODE_LIGHT, MobileSheet.t("浅色", "Light")},
            {MobileTheme.MODE_DARK, MobileSheet.t("深色", "Dark")}
        };
        for (int i = 0; i < modes.length; i++) {
            String key = modes[i][0];
            String label = modes[i][1];
            boolean selected = key.equals(themeMode);
            Button seg = button(themeRow, label, () -> setThemeMode(key));
            buttonSurface(seg, selected ? theme.accentSoft : theme.surfaceAlt, selected ? ACTION : NOTE,
                selected ? ACTION : 0);
            seg.setTextSize(13);
            seg.setMinHeight(dp(40));
            seg.setMinimumHeight(dp(40));
            LinearLayout.LayoutParams segLp = new LinearLayout.LayoutParams(0, -2, 1);
            if (i > 0) segLp.setMarginStart(dp(8));
            seg.setLayoutParams(segLp);
        }

        // Workspace connection card
        LinearLayout connection = settingsCard(client.isPersonal()
            ? MobileSheet.t("工作区", "Workspace")
            : MobileSheet.t("电脑连接", "My computer"));
        if (client.isPersonal()) {
            listAction(connection, MobileSheet.t("连接到我的电脑", "Open shared workspace"), this::openShared);
        } else {
            disclosure(connection, MobileSheet.t("连接详情", "Connection details"), details -> {
                if (details.getChildCount() == 0)
                    text(details, client.home, 14, NOTE, false).setTextIsSelectable(true);
            });
            listAction(connection, MobileSheet.t("切换已配对电脑", "Switch paired device"), this::showPairing);
            listAction(connection, MobileSheet.t("切换到手机本地工作区", "Open on-device workspace"), () -> openPersonal(false, true));
            listAction(connection, MobileSheet.t("复制设备 ID", "Copy device ID"), () -> {
                ClipboardManager clipboard = getSystemService(ClipboardManager.class);
                if (clipboard != null) {
                    clipboard.setPrimaryClip(ClipData.newPlainText("Mocon device ID", client.deviceId));
                    message(MobileSheet.t("已复制设备 ID", "Device ID copied"));
                }
            });
        }

        // Voice & On-device model card
        LinearLayout modelCard = settingsCard(MobileSheet.t("语音与端侧模型", "Voice & On-device model"));
        Switch automaticSpeech = new Switch(this);
        automaticSpeech.setText(MobileSheet.t("自动朗读新回复", "Read new replies aloud"));
        automaticSpeech.setTextColor(INK);
        automaticSpeech.setMinHeight(dp(48));
        automaticSpeech.setChecked(autoReadReplies);
        automaticSpeech.setOnCheckedChangeListener((control, enabled) -> {
            autoReadReplies = enabled;
            getPreferences(MODE_PRIVATE).edit().putBoolean("auto_read_replies", enabled).apply();
        });
        modelCard.addView(automaticSpeech, new LinearLayout.LayoutParams(-1, -2));
        text(modelCard, MobileSheet.t("优先使用手机系统端侧模型，无系统支持时自动使用本地 GGUF 模型。",
            "Mocon uses Android’s system model when available, with optional GGUF fallback."), 13, NOTE, false);
        listAction(modelCard, local.hasModel()
            ? MobileSheet.t("替换本地离线模型 (GGUF)", "Replace backup GGUF")
            : MobileSheet.t("导入本地离线模型 (GGUF)", "Import backup GGUF"), this::pickModel);
        if (localIntent.available()) listAction(modelCard, MobileSheet.t("本地意图推荐设置", "Local workflow recommendation"), this::configureLocalIntent);

        if (!client.isPersonal()) {
            LinearLayout danger = settingsCard(null);
            quiet(danger, MobileSheet.t("断开当前电脑连接", "Disconnect this device"), () -> {
                final Dialog[] sheetRef = new Dialog[1];
                sheetRef[0] = MobileSheet.show(this, theme,
                    MobileSheet.t("断开当前连接？", "Disconnect this phone?"),
                    MobileSheet.t("断开后可随时重新扫码或输入 6 位配对码连接。", "You can join again with a new invitation from your computer."),
                    false, body -> {
                        primary(body, MobileSheet.t("确认断开", "Disconnect"), () -> {
                            if (sheetRef[0] != null) sheetRef[0].dismiss();
                            workerAlias = null;
                            local.stop();
                            TaskPush.forget(this);
                            EdgeClient.forget(this);
                            closeEdge();
                            clearPendingSubmission();
                            openPersonal(false, true);
                        });
                    });
            });
        }
    }

    private static String taskPath(TaskFilter filter, String before, String query) {
        String path = filter.path(before);
        return query.isEmpty() ? path : path + (path.contains("?") ? "&" : "?") + "q=" + Uri.encode(query);
    }

    private void showKeyboard(View target) {
        if (target == null) return;
        InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        if (imm != null) imm.showSoftInput(target, InputMethodManager.SHOW_IMPLICIT);
    }

    private void hideKeyboard(View target) {
        InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        if (imm != null && target != null) imm.hideSoftInputFromWindow(target.getWindowToken(), 0);
    }

    private void editTaskSearch() {
        if (openTaskSearchBar != null) {
            openTaskSearchBar.run();
        } else {
            showTasks();
            main.post(() -> {
                if (openTaskSearchBar != null) openTaskSearchBar.run();
            });
        }
    }

    private void addTaskPage(EdgeClient client, TaskFilter filter, LinearLayout rows, JSONObject listing,
                             boolean first, String query) throws Exception {
        JSONArray tasks = listing.getJSONArray("tasks");
        String next = listing.isNull("next_before") ? null : EdgeClient.id(listing, "next_before");
        if (first && tasks.length() == 0) {
            TextView empty = text(rows, query.isEmpty() ? filter.empty : "No matches. Try words from a task, reply, or file.",
                15, NOTE, false);
            empty.setGravity(Gravity.CENTER);
            empty.setPadding(dp(12), dp(36), dp(12), dp(36));
        }
        for (int index = 0; index < tasks.length(); index++) {
            JSONObject task = tasks.getJSONObject(index);
            String id = EdgeClient.id(task);
            String label = task.optString("title", "Untitled task");
            if (task.optBoolean("pinned") && filter != TaskFilter.PINNED) label = "Pinned · " + label;
            String match = task.isNull("matched_run_id") ? null : EdgeClient.id(task, "matched_run_id");
            Button row = listAction(rows, label, () -> {
                if (match == null) showTask(id);
                else showRun(match, "Back to search results", this::showTasks);
            });
            row.setBackground(actionSurface(WHITE, BORDER, 18));
            row.setMinHeight(dp(64));
            row.setPadding(dp(16), dp(12), dp(16), dp(12));
            ((LinearLayout.LayoutParams) row.getLayoutParams()).bottomMargin = dp(8);
            row.setMaxLines(2);
            row.setEllipsize(TextUtils.TruncateAt.END);
            row.setCompoundDrawablePadding(dp(12));
            row.setCompoundDrawablesRelative(icon(R.drawable.ic_task, 20, ACTION), null, null, null);
        }
        if (next != null) {
            Button older = button(rows, query.isEmpty() ? "Older tasks" : "More results", () -> { });
            older.setOnClickListener(view -> {
                if (query.isEmpty() && sessionWatch != null) sessionWatch.paged = true;
                older.setEnabled(false);
                message("Loading tasks…");
                fetch(() -> client.tasks(taskPath(filter, next, query), filter == TaskFilter.CURRENT), page -> {
                    message("");
                    rows.removeView(older);
                    addTaskPage(client, filter, rows, page, false, query);
                }, () -> older.setEnabled(true), () -> older.getParent() == rows && rows.isAttachedToWindow());
            });
        }
    }

    private void showLibrary(JSONObject capabilities, boolean canSearchRelated, String task, String title,
                             String query, boolean includeRelated) {
        screen("library", task == null ? "Local library" : title);
        pageBack = task == null ? this::showTasks
            : () -> showLibrary(capabilities, canSearchRelated, null, null, "", false);
        button(page, task == null ? "All tasks" : "All library documents", pageBack);
        if (task != null && capabilities.optBoolean("library_site_export")) {
            button(page, "Save offline HTML", () -> chooseLibrarySiteDestination(task));
        }
        JSONArray formats = capabilities.optJSONArray("library_upload_formats");
        int maximum = capabilities.optInt("max_library_files");
        if (task == null && capabilities.optBoolean("paired_document_uploads") && formats != null && maximum > 0) {
            Set<String> supported = new HashSet<>();
            for (int i = 0; i < formats.length(); i++) supported.add(formats.optString(i));
            button(page, "Create knowledge base",
                () -> showLibraryImport(capabilities, canSearchRelated, maximum, supported));
        }
        EditText keyword = input("Search approved documents", InputType.TYPE_CLASS_TEXT);
        keyword.setSingleLine();
        keyword.setImeOptions(EditorInfo.IME_ACTION_SEARCH);
        keyword.setText(query);
        CheckBox related = new CheckBox(this);
        related.setText("Include related passages");
        related.setTextSize(17);
        related.setMinHeight(dp(48));
        related.setChecked(includeRelated);
        if (canSearchRelated) page.addView(related);
        Button search = primary(page, "Search", () -> { });
        LinearLayout results = new LinearLayout(this);
        results.setOrientation(LinearLayout.VERTICAL);
        page.addView(results);
        Runnable submit = () -> {
            String phrase = keyword.getText().toString().trim();
            if (phrase.isEmpty()) {
                keyword.setError("Enter a word or phrase.");
                keyword.requestFocus();
                return;
            }
            if (!search.isEnabled()) return;
            boolean semantic = canSearchRelated && related.isChecked();
            InputMethodManager keyboard = getSystemService(InputMethodManager.class);
            if (keyboard != null) keyboard.hideSoftInputFromWindow(keyword.getWindowToken(), 0);
            search.setEnabled(false);
            keyword.setEnabled(false);
            related.setEnabled(false);
            results.removeAllViews();
            message("Searching the home node…");
            EdgeClient client = edge;
            String path = task == null ? "library/search" : "library/search?task_id=" + task;
            fetch(() -> client.post(path,
                new JSONObject().put("keyword", phrase).put("semantic", semantic).put("limit", 10), null),
                result -> showLibraryHits(results, result,
                    () -> showLibrary(capabilities, canSearchRelated, task, title, phrase, semantic)), () -> {
                    search.setEnabled(true);
                    keyword.setEnabled(true);
                    related.setEnabled(true);
                });
        };
        search.setOnClickListener(view -> submit.run());
        keyword.setOnEditorActionListener((view, action, event) -> {
            if (action != EditorInfo.IME_ACTION_SEARCH) return false;
            submit.run();
            return true;
        });
        if (!query.isEmpty()) submit.run();
    }

    private void chooseLibrarySiteDestination(String task) {
        if (preparingLibrarySite || librarySiteToSave != null) return;
        preparingLibrarySite = true;
        message("Preparing the offline page…");
        EdgeClient client = edge;
        int view = viewId;
        File staged = new File(getCacheDir(), "library-site-" + UUID.randomUUID() + ".html");
        net.execute(() -> {
            Exception failure = null;
            try { client.downloadLibrarySite(task, staged); }
            catch (Exception error) { failure = error; }
            Exception result = failure;
            main.post(() -> {
                preparingLibrarySite = false;
                if (view != viewId || isDestroyed() || client != edge) {
                    staged.delete();
                    return;
                }
                if (!foreground) {
                    staged.delete();
                    message("Export was interrupted. Tap Save offline HTML to try again.");
                    return;
                }
                if (result != null) {
                    staged.delete();
                    report(result);
                    return;
                }
                Intent picker = new Intent(Intent.ACTION_CREATE_DOCUMENT).setType("text/html")
                    .addCategory(Intent.CATEGORY_OPENABLE).putExtra(Intent.EXTRA_TITLE, "knowledge.html");
                librarySiteToSave = staged;
                message("");
                try { startActivityForResult(picker, SAVE_LIBRARY_SITE); }
                catch (ActivityNotFoundException error) {
                    librarySiteToSave = null;
                    staged.delete();
                    message("No file picker is available to save the page.");
                }
            });
        });
    }

    private void saveLibrarySite(File staged, Uri destination) {
        if (destination == null) {
            if (staged != null) staged.delete();
            return;
        }
        message("Saving the offline page…");
        fetch(() -> {
            try {
                if (staged == null || !staged.isFile()) throw new IOException("Export expired. Download the page again.");
                try (OutputStream output = getContentResolver().openOutputStream(destination, "w")) {
                    if (output == null) throw new IOException("The selected destination could not be opened.");
                    Files.copy(staged.toPath(), output);
                }
                return true;
            } catch (Exception error) {
                // ACTION_CREATE_DOCUMENT gave us a newly created destination. Remove an incomplete copy.
                try { DocumentsContract.deleteDocument(getContentResolver(), destination); }
                catch (Exception cleanup) { error.addSuppressed(cleanup); }
                throw error;
            } finally {
                if (staged != null) staged.delete();
            }
        }, saved -> message("Offline HTML saved."), null);
    }

    private static final class LibraryImport {
        List<Uri> files = java.util.Collections.emptyList();
        final List<String> uploads = new ArrayList<>();
        final String key = UUID.randomUUID().toString();
        boolean busy;
    }

    private void showLibraryImport(JSONObject capabilities, boolean related, int maximum, Set<String> formats) {
        screen("library-import", "Create knowledge base");
        EdgeClient client = edge;
        LibraryImport draft = new LibraryImport();
        pageBack = () -> {
            if (draft.busy) return;
            if (!draft.uploads.isEmpty()) net.execute(() -> discardLibraryUploads(client, draft.uploads));
            showLibrary(capabilities, related, null, null, "", false);
        };
        button(page, "Back to library", pageBack);
        EditText title = input("Knowledge base name", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        title.setSingleLine();
        TextView count = text(page, "Select up to " + maximum + " documents.", 16, NOTE, false);
        Button choose = button(page, "Choose files", () -> { });
        Button create = primary(page, "Create and open", () -> { });
        create.setEnabled(false);
        choose.setOnClickListener(view -> {
            libraryFilesPicked = files -> {
                if (files.size() > maximum) {
                    message("Select at most " + maximum + " documents.");
                    return;
                }
                draft.files = files;
                count.setText(files.size() + " selected");
                create.setEnabled(!files.isEmpty());
                message("");
            };
            Intent picker = new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*")
                .addCategory(Intent.CATEGORY_OPENABLE).putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            startActivityForResult(picker, SELECT_LIBRARY_FILES);
        });
        create.setOnClickListener(view -> {
            String name = title.getText().toString().trim();
            if (name.isEmpty() || name.codePointCount(0, name.length()) > 96
                || name.codePoints().anyMatch(Character::isISOControl)) {
                title.setError("Enter a name with 1–96 characters on one line.");
                return;
            }
            int screen = viewId;
            choose.setEnabled(false);
            create.setEnabled(false);
            title.setEnabled(false);
            draft.busy = true;
            message("Creating knowledge base…");
            fetch(() -> importLibrary(client, draft, formats, name, screen), result -> {
                if (!"complete".equals(result.optString("status"))
                    || result.getJSONArray("attachments").length() != draft.files.size()) {
                    throw new IOException("The home node has not confirmed the complete import.");
                }
                showLibrary(capabilities, related, EdgeClient.id(result, "task_id"), name, "", false);
                message("Imported " + draft.files.size() + " documents.");
            }, () -> {
                draft.busy = false;
                choose.setEnabled(draft.uploads.isEmpty());
                title.setEnabled(draft.uploads.isEmpty());
                create.setEnabled(true);
                create.setText(draft.uploads.isEmpty() ? "Create and open" : "Retry import");
            });
        });
    }

    private JSONObject importLibrary(EdgeClient client, LibraryImport draft, Set<String> formats,
                                     String title, int screen) throws Exception {
        if (draft.uploads.isEmpty()) {
            for (Uri uri : draft.files) {
                PhoneDocument document = new PhoneDocument(uri, getCacheDir(), formats, true);
                try {
                    JSONObject upload = document.send(getContentResolver(), client, progress -> main.post(() -> {
                        if (viewId == screen) message(progress);
                    }));
                    draft.uploads.add(upload.getString("upload_id"));
                } catch (Exception error) {
                    String partial = document.cancel();
                    if (partial != null) draft.uploads.add(partial);
                    discardLibraryUploads(client, draft.uploads);
                    draft.uploads.clear();
                    throw error;
                }
            }
        }
        try {
            return client.createLibrary("创建知识库：" + title, draft.uploads, draft.key);
        } catch (EdgeClient.Failure error) {
            if (error.status == 404 || error.status == 400) {
                discardLibraryUploads(client, draft.uploads);
                draft.uploads.clear();
            }
            throw error;
        }
    }

    private void discardLibraryUploads(EdgeClient client, List<String> uploads) {
        for (String id : new HashSet<>(uploads)) {
            try { client.removeUpload(id); }
            catch (Exception unavailable) { /* The home node expires abandoned uploads. */ }
        }
    }

    private void showLibraryHits(LinearLayout results, JSONObject result, Runnable back) throws Exception {
        String semantic = result.optString("semantic");
        if ("indexing".equals(semantic)) message("The home node is indexing more documents. Search again to check for more matches.");
        else if ("unavailable".equals(semantic)) message("Related passages are unavailable. Showing exact matches.");
        else message("");
        JSONArray hits = result.getJSONArray("hits");
        if (hits.length() == 0) text(results, "No matches. Try a shorter phrase.", 17, NOTE, false);
        for (int i = 0; i < hits.length(); i++) {
            JSONObject hit = hits.getJSONObject(i);
            String file = hit.getString("file");
            String path = "library/source?ref=" + Uri.encode(hit.getString("citation"));
            String run = hit.isNull("source_run_id") ? null : EdgeClient.id(hit, "source_run_id");
            text(results, file, 17, INK, true);
            text(results, hit.getJSONObject("excerpt").getString("text"), 16, INK, false);
            button(results, "Open source", () -> openSourcePath(path,
                run == null ? null : () -> showRun(run, "Back to library", back)))
                .setContentDescription("Open source " + file);
        }
        if (result.optBoolean("truncated")) text(results, "More matches. Narrow your search to see them.", 15, NOTE, false);
    }

    private void showMemories(Long before, boolean candidates) {
        screen("memories", "Workflow memory");
        pageBack = before == null ? this::showTasks : () -> showMemories(null, candidates);
        button(page, before == null ? "All tasks" : "Latest memories", pageBack);
        if (candidates) {
            button(page, "Find memories in history", () -> showMemoryCandidates("", null, before));
        }
        EdgeClient client = edge;
        message("Loading memories…");
        fetch(() -> client.get("memories" + (before == null ? "" : "?before=" + before)), result -> {
            message("");
            JSONArray notes = result.getJSONArray("memories");
            if (notes.length() == 0) text(page, "Save a line from a completed workflow reply to remember it.", 17, NOTE, false);
            for (int i = 0; i < notes.length(); i++) {
                JSONObject note = notes.getJSONObject(i);
                Button item = button(page, note.getString("text"), () -> showMemory(note, () -> showMemories(before, candidates)));
                item.setMaxLines(2);
                item.setEllipsize(android.text.TextUtils.TruncateAt.END);
                item.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
            }
            if (!result.isNull("next_before")) {
                long cursor = result.getLong("next_before");
                button(page, "Older memories", () -> showMemories(cursor, candidates));
            }
        }, null);
    }

    private void showMemoryCandidates(String query, Long before, Long memoryPage) {
        screen("memory-candidates", "Find memories in history", "Back to memories", () -> showMemories(memoryPage, true));
        EditText search = input("Phrase from a reply", InputType.TYPE_CLASS_TEXT);
        search.setSingleLine();
        search.setImeOptions(android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH);
        search.setText(query);
        Runnable submit = () -> {
            String phrase = search.getText().toString().trim();
            if (phrase.isEmpty() || phrase.codePointCount(0, phrase.length()) > 96
                    || phrase.codePoints().anyMatch(Character::isISOControl)) {
                search.setError("Enter a phrase of 1 to 96 characters.");
                search.requestFocus();
                return;
            }
            showMemoryCandidates(phrase, null, memoryPage);
        };
        search.setOnEditorActionListener((v, action, event) -> {
            if (action != android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH) return false;
            submit.run();
            return true;
        });
        primary(page, "Search replies", submit);
        if (query.isEmpty()) return;
        if (before != null) button(page, "Latest replies", () -> showMemoryCandidates(query, null, memoryPage));
        EdgeClient client = edge;
        String path = "memories/candidates?q=" + Uri.encode(query) + (before == null ? "" : "&before=" + before);
        Runnable back = () -> showMemoryCandidates(query, before, memoryPage);
        message("Searching replies…");
        fetch(() -> client.get(path), result -> {
            message("");
            JSONArray matches = result.getJSONArray("candidates");
            boolean more = !result.isNull("next_before");
            if (matches.length() == 0) text(page, more ? "No match on this page. Search earlier replies to continue."
                : "No matching replies. Try a shorter phrase.", 17, NOTE, false);
            for (int i = 0; i < matches.length(); i++) {
                JSONObject note = matches.getJSONObject(i);
                String excerpt = note.getString("excerpt").trim();
                String run = EdgeClient.id(note, "source_run_id");
                int line = note.getInt("line");
                text(page, note.getString("source_task") + " · Line " + line, 15, NOTE, true);
                text(page, excerpt, 17, INK, false).setTextIsSelectable(true);
                button(page, "Open reply", () -> showRun(run, "Back to search", back));
                button(page, "Save to workflow memory", () -> loadMemoryLine(note, original -> {
                    if (!original.contains(excerpt)) {
                        message("The source line changed. Search again to refresh it.");
                        return;
                    }
                    editMemory(note.put("text", excerpt), original, back);
                }));
            }
            if (more) {
                long cursor = result.getLong("next_before");
                button(page, "Search earlier replies", () -> showMemoryCandidates(query, cursor, memoryPage));
            }
        }, null, () -> true, error -> {
            report(error);
            if (edge == client) button(page, "Try again", back);
        });
    }

    private void showMemory(JSONObject note, Runnable back) {
        screen("memory", "Workflow memory");
        pageBack = back;
        button(page, "Back", back);
        text(page, note.optString("source_task") + " · " + note.optString("workflow"), 15, NOTE, false);
        text(page, note.optString("text"), 17, INK, false).setTextIsSelectable(true);
        int line = note.optInt("line");
        button(page, "View source line " + line, () -> loadMemoryLine(note, original -> {
            String run = EdgeClient.id(note, "source_run_id");
            new AlertDialog.Builder(this).setTitle("Source line " + line).setMessage(original)
                .setPositiveButton("Open source run", (dialog, which) -> showRun(run, "Back to memory", () -> showMemory(note, back)))
                .setNegativeButton("Close", null).show();
        }));
        button(page, "Edit memory", () -> loadMemoryLine(note, original -> editMemory(note, original, back)));
        button(page, "Remove memory", () -> new AlertDialog.Builder(this).setTitle("Remove this memory?")
            .setMessage("Future runs will use the remaining memories.")
            .setNegativeButton("Cancel", null).setPositiveButton("Remove", (dialog, which) -> {
                EdgeClient client = edge;
                message("Removing memory…");
                fetch(() -> client.revokeMemory(note.getLong("id"), note.getLong("revision")), result -> back.run(), null);
            }).show());
    }

    private void loadMemoryLine(JSONObject note, Outcome<String> next) {
        EdgeClient client = edge;
        message("Opening source…");
        fetch(() -> client.get("runs/" + EdgeClient.id(note, "source_run_id")), source -> {
            String original = memorySourceLine(source.getString("reply"), note.getInt("line"));
            if (original.isEmpty()) {
                message("The original line is no longer available.");
                return;
            }
            message("");
            next.done(original);
        }, null);
    }

    private static String memorySourceLine(String reply, int line) {
        if (line < 1) return "";
        int start = 0;
        for (int current = 1; current < line; current++) {
            start = reply.indexOf('\n', start) + 1;
            if (start == 0) return "";
        }
        int end = reply.indexOf('\n', start);
        return reply.substring(start, end < 0 ? reply.length() : end).trim();
    }

    private void chooseMemoryLine(String run, String reply, int offset, int firstLine, Runnable previous, Runnable back) {
        List<Integer> numbers = new ArrayList<>();
        List<String> labels = new ArrayList<>();
        int start = offset;
        int number = firstLine;
        while (start < reply.length() && labels.size() < 24) {
            int newline = reply.indexOf('\n', start);
            int end = newline < 0 ? reply.length() : newline;
            String line = reply.substring(start, end).trim();
            if (!line.isEmpty()) {
                numbers.add(number);
                labels.add(number + " · " + memoryExcerpt(line, 140));
            }
            start = newline < 0 ? reply.length() : end + 1;
            number++;
        }
        if (numbers.isEmpty()) { message("No more source lines."); return; }
        AlertDialog.Builder picker = new AlertDialog.Builder(this).setTitle("Choose a source line")
            .setItems(labels.toArray(new String[0]), (dialog, choice) -> {
                int line = numbers.get(choice);
                String original = memorySourceLine(reply, line);
                try {
                    JSONObject note = new JSONObject().put("source_run_id", run).put("line", line)
                        .put("text", memoryExcerpt(original, 500));
                    editMemory(note, original, back);
                } catch (org.json.JSONException error) { report(error); }
            }).setNegativeButton("Cancel", null);
        if (previous != null) picker.setNeutralButton("Earlier lines", (dialog, which) -> previous.run());
        if (start < reply.length()) {
            int nextOffset = start;
            int nextLine = number;
            picker.setPositiveButton("More lines", (dialog, which) -> chooseMemoryLine(run, reply, nextOffset, nextLine,
                () -> chooseMemoryLine(run, reply, offset, firstLine, previous, back), back));
        }
        picker.show();
    }

    private static String memoryExcerpt(String text, int limit) {
        return text.codePointCount(0, text.length()) <= limit ? text : text.substring(0, text.offsetByCodePoints(0, limit));
    }

    private void editMemory(JSONObject note, String original, Runnable back) {
        boolean existing = note.has("revision");
        screen("memory-edit", existing ? "Edit memory" : "Save to workflow memory");
        pageBack = existing ? () -> showMemory(note, back) : back;
        button(page, "Back", pageBack);
        text(page, "Source line " + note.optInt("line"), 15, NOTE, true);
        text(page, memoryExcerpt(original, 500), 16, NOTE, false).setTextIsSelectable(true);
        EditText field = input("Memory", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        field.setMinLines(3);
        field.setText(note.optString("text"));
        Button save = primary(page, existing ? "Save changes" : "Confirm memory", () -> { });
        save.setOnClickListener(v -> {
            try {
                String value = field.getText().toString().trim();
                if (value.isEmpty() || value.codePointCount(0, value.length()) > 500) {
                    field.setError("Enter 1 to 500 characters.");
                    field.requestFocus();
                    return;
                }
                String path = "runs/" + EdgeClient.id(note, "source_run_id") + "/memory/" + note.getInt("line");
                JSONObject input = new JSONObject().put("text", value);
                if (existing) input.put("revision", note.getLong("revision"));
                EdgeClient client = edge;
                save.setEnabled(false);
                message("Saving memory…");
                fetch(() -> client.put(path, input), saved -> showMemory(saved, back), () -> save.setEnabled(true));
            } catch (org.json.JSONException error) { report(error); }
        });
    }

    private void showArtifacts(String query, String before) {
        screen("artifacts", MobileSheet.t("文件", "Files"), MobileSheet.t("返回任务", "Back to tasks"), this::showTasks);
        LinearLayout searchBar = new LinearLayout(this);
        searchBar.setOrientation(LinearLayout.HORIZONTAL);
        searchBar.setGravity(Gravity.CENTER_VERTICAL);
        searchBar.setBackground(actionSurface(theme.surface, theme.border, 22));
        searchBar.setPadding(dp(14), dp(4), dp(8), dp(4));
        searchBar.setMinimumHeight(dp(44));
        LinearLayout.LayoutParams searchLp = new LinearLayout.LayoutParams(-1, -2);
        searchLp.topMargin = dp(8);
        searchLp.bottomMargin = dp(8);
        page.addView(searchBar, searchLp);

        ImageView searchGlyph = new ImageView(this);
        searchGlyph.setImageDrawable(icon(R.drawable.ic_search, 18, NOTE));
        LinearLayout.LayoutParams sgLp = new LinearLayout.LayoutParams(dp(18), dp(18));
        sgLp.setMarginEnd(dp(10));
        searchBar.addView(searchGlyph, sgLp);

        EditText search = new EditText(this);
        search.setBackground(null);
        search.setHint("Search file name or task title…");
        search.setHintTextColor(theme.muted);
        search.setTextColor(INK);
        search.setTextSize(14);
        search.setSingleLine(true);
        search.setPadding(0, dp(6), 0, dp(6));
        search.setText(query);
        search.setImeOptions(EditorInfo.IME_ACTION_SEARCH);
        searchBar.addView(search, new LinearLayout.LayoutParams(0, -2, 1));

        Runnable submit = () -> showArtifacts(search.getText().toString().trim(), null);
        search.setOnEditorActionListener((view, action, event) -> {
            if (action != EditorInfo.IME_ACTION_SEARCH) return false;
            hideKeyboard(search);
            submit.run();
            return true;
        });
        ImageButton clearBtn = iconButton(searchBar, "Clear search", R.drawable.ic_close, false, () -> {
            search.setText("");
            if (!query.isEmpty()) showArtifacts("", null);
        });
        clearBtn.setLayoutParams(new LinearLayout.LayoutParams(dp(34), dp(34)));
        clearBtn.setPadding(dp(8), dp(8), dp(8), dp(8));
        clearBtn.setVisibility(query.isEmpty() ? View.GONE : View.VISIBLE);
        if (before != null) button(page, "First page", () -> showArtifacts(query, null));

        EdgeClient client = edge;
        String path = "artifacts?q=" + Uri.encode(query) + (before == null ? "" : "&before=" + Uri.encode(before));
        message(MobileSheet.t("正在加载文件…", "Loading delivered files…"));
        fetch(() -> client.get(path), result -> {
            message("");
            JSONArray items = result.getJSONArray("artifacts");
            if (items.length() == 0) {
                text(page, query.isEmpty()
                    ? MobileSheet.t("任务产出的文件会出现在这里。", "Files will appear here after a task delivers them.")
                    : MobileSheet.t("没有找到匹配的文件。", "No matching files. Try part of the file name."), 15, NOTE, false);
            }
            for (int i = 0; i < items.length(); i++) {
                JSONObject item = items.getJSONObject(i);
                String run = item.getString("run_id");
                String title = item.getString("task_title") + (item.optBoolean("archived") ? " · Archived" : "");
                button(page, item.getString("name") + "\n" + title,
                    () -> showRun(run, MobileSheet.t("返回文件", "Back to files"), () -> showArtifacts(query, before)));
            }
            if (!result.isNull("next_before")) {
                String cursor = result.getString("next_before");
                button(page, MobileSheet.t("加载更多", "More files"), () -> showArtifacts(query, cursor));
            }
        }, null, () -> "artifacts".equals(currentScreen), error -> {
            message("");
            if (client.isPersonal()) {
                addPluginGuidanceCard(
                    MobileSheet.t("跨设备文件同步需要连接电脑", "Connect your computer for synced files"),
                    MobileSheet.t("手机本地模式仅保留端侧对话；连接电脑后即可随时查看、搜索和预览电脑端产出的全部文件。",
                        "On-device mode focuses on private local chats. Connect your computer to browse and preview synced files here."));
            } else {
                report(error);
            }
        });
    }

    private void showKnowledge(String query, Long before, boolean reviewIssues, boolean issuesOnly) {
        screen("knowledge", "Knowledge");
        pageBack = before == null ? this::showTasks : () -> showKnowledge(query, null, reviewIssues, issuesOnly);
        button(page, "All tasks", this::showTasks);
        EditText search = input("Search knowledge pages", InputType.TYPE_CLASS_TEXT);
        search.setSingleLine();
        search.setText(query);
        button(page, "Search", () -> showKnowledge(search.getText().toString().trim(), null, reviewIssues, issuesOnly));
        if (reviewIssues) {
            Switch issues = new Switch(this);
            issues.setText("Review issues only");
            issues.setTextColor(INK);
            issues.setMinHeight(dp(48));
            issues.setChecked(issuesOnly);
            issues.setOnCheckedChangeListener((control, checked) ->
                showKnowledge(search.getText().toString().trim(), null, true, checked));
            page.addView(issues, new LinearLayout.LayoutParams(-1, -2));
        }
        EdgeClient client = edge;
        String path = "knowledge?q=" + Uri.encode(query) + (before == null ? "" : "&before=" + before)
            + (issuesOnly ? "&issues_only=true" : "");
        message("Loading knowledge…");
        fetch(() -> client.get(path), result -> {
            message("");
            JSONArray items = result.getJSONArray("pages");
            if (items.length() == 0) {
                String empty = issuesOnly ? "No matching review issues. Turn off the filter to see all pages."
                    : query.isEmpty() ? "No saved knowledge yet." : "No matching pages.";
                text(page, empty, 17, NOTE, false);
            }
            addKnowledgeLinks(items, () -> showKnowledge(query, before, reviewIssues, issuesOnly));
            if (!result.isNull("next_before")) {
                long cursor = result.getLong("next_before");
                button(page, "Older knowledge pages", () -> showKnowledge(query, cursor, reviewIssues, issuesOnly));
            }
        }, null);
    }

    private void addKnowledgeLinks(JSONArray items, Runnable back) throws Exception {
        for (int i = 0; i < items.length(); i++) {
            JSONObject summary = items.getJSONObject(i);
            long id = summary.getLong("id");
            button(page, summary.getString("title"), () -> openKnowledgePage(id, back));
            String matched = summary.optString("matched_text", "");
            if (!matched.isEmpty()) text(page, matched, 15, NOTE, false);
        }
    }

    private void openKnowledgePage(long id, Runnable back) {
        EdgeClient client = edge;
        message("Opening knowledge page…");
        fetch(() -> client.get("knowledge/" + id), result -> showKnowledgePage(result, back), null);
    }

    private void showKnowledgePage(JSONObject result, Runnable back) throws Exception {
        JSONObject summary = result.getJSONObject("page");
        long id = summary.getLong("id");
        String run = EdgeClient.id(summary, "source_run_id");
        screen("knowledge-page", summary.getString("title"));
        pageBack = back;
        Runnable reopen = () -> openKnowledgePage(id, back);
        button(page, "Back", back);
        button(page, "Open source run", () -> showRun(run, "Back to knowledge page", reopen));
        button(page, "Edit knowledge page", () -> editKnowledge(result, reopen, back));
        if (result.optBoolean("ask_available")) addKnowledgeQuestion(id, summary.getLong("revision"), reopen);
        String tags = knowledgeTags(summary);
        if (!tags.isEmpty()) text(page, "Tags · " + tags, 16, NOTE, false);
        String notes = result.optString("notes");
        if (!notes.isEmpty()) {
            text(page, "Notes", 16, NOTE, true);
            text(page, notes, 17, INK, false).setTextIsSelectable(true);
        }
        String answer = result.optString("answer", "");
        if (!answer.isEmpty()) {
            text(page, "Saved answer", 16, NOTE, true);
            text(page, answer, 17, INK, false).setTextIsSelectable(true);
        }
        JSONObject report = result.getJSONObject("report");
        JSONArray findings = report.getJSONArray("findings");
        for (int i = 0; i < findings.length(); i++) {
            JSONObject item = findings.getJSONObject(i);
            text(page, item.getString("claim"), 19, INK, true);
            if ("inference".equals(item.optString("kind"))) text(page, "Inference", 15, NOTE, false);
            showKnowledgeEvidence(run, item.getJSONArray("evidence"), "Evidence");
            showKnowledgeEvidence(run, item.getJSONArray("counterevidence"), "Counterevidence");
        }
        JSONArray questions = report.getJSONArray("open_questions");
        if (questions.length() > 0) {
            text(page, "Open questions", 16, NOTE, true);
            for (int i = 0; i < questions.length(); i++) text(page, questions.getString(i), 17, INK, false);
        }
        showKnowledgeResolutions(result, summary, back);
        showKnowledgeReviews(result.optJSONArray("reviews"), summary, result.optBoolean("resolution_available"), back, reopen);
        JSONArray links = result.getJSONArray("links");
        if (links.length() > 0) {
            text(page, "Related pages", 16, NOTE, true);
            addKnowledgeLinks(links, reopen);
        }
        JSONArray backlinks = result.getJSONArray("backlinks");
        if (backlinks.length() > 0) {
            text(page, "Pages linking here", 16, NOTE, true);
            addKnowledgeLinks(backlinks, reopen);
        }
    }

    private void addKnowledgeQuestion(long id, long revision, Runnable reopen) {
        LinearLayout form = new LinearLayout(this);
        form.setOrientation(LinearLayout.VERTICAL);
        form.setVisibility(View.GONE);
        button(page, "Ask about this page", () -> {
            form.setVisibility(form.getVisibility() == View.VISIBLE ? View.GONE : View.VISIBLE);
        });
        page.addView(form);
        EditText question = input(form, "Question", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        Button send = primary(form, "Send question", () -> { });
        send.setOnClickListener(new View.OnClickListener() {
            private String previous;
            private String key;

            @Override public void onClick(View view) {
                String text = question.getText().toString().trim();
                if (text.isEmpty()) { question.setError("Enter a question."); return; }
                if (!text.equals(previous)) {
                    previous = text;
                    key = UUID.randomUUID().toString();
                }
                String requestKey = key;
                EdgeClient client = edge;
                send.setEnabled(false);
                message("Sending question…");
                fetch(() -> client.post("knowledge/" + id + "/ask",
                        new JSONObject().put("revision", revision).put("text", text), requestKey),
                    run -> showRun(EdgeClient.id(run), "Back to knowledge page", reopen),
                    () -> send.setEnabled(true));
            }
        });
    }

    private void showKnowledgeResolutions(JSONObject result, JSONObject summary, Runnable back) throws JSONException {
        JSONArray resolutions = result.optJSONArray("resolutions");
        if (resolutions == null || resolutions.length() == 0) return;
        text(page, "Reviewed conclusions", 16, NOTE, true);
        for (int i = 0; i < resolutions.length(); i++) {
            JSONObject item = resolutions.getJSONObject(i);
            String original = item.getString("subject_claim");
            String adopted = "compared_page".equals(item.getString("choice")) ? item.getString("candidate_claim") : original;
            text(page, adopted, 17, INK, true).setTextIsSelectable(true);
            text(page, "Original conclusion · " + original, 16, NOTE, false).setTextIsSelectable(true);
            JSONObject candidate = item.getJSONObject("page");
            long candidateId = candidate.getLong("id");
            button(page, candidate.getString("title") + " · revision " + candidate.getLong("revision"),
                () -> openKnowledgePage(candidateId, () -> openKnowledgePage(summary.optLong("id"), back)));
            if (result.optBoolean("resolution_available")) {
                JSONObject edit = new JSONObject().put("action", "revoke").put("index", i);
                button(page, "Undo adoption", () -> saveKnowledgeResolution(summary, edit, back));
            }
        }
    }

    private void saveKnowledgeResolution(JSONObject summary, JSONObject edit, Runnable back) {
        EdgeClient client = edge;
        if (client == null) return;
        String path = "knowledge/" + summary.optLong("id") + "/" + summary.optLong("revision") + "/resolution";
        message("Saving reviewed conclusion…");
        fetch(() -> client.put(path, edit), updated -> showKnowledgePage(updated, back), null);
    }

    private void showKnowledgeReviews(JSONArray reviews, JSONObject summary, boolean canResolve, Runnable back,
                                      Runnable reopen) throws JSONException {
        if (reviews == null) return;
        for (int i = 0; i < reviews.length(); i++) {
            JSONObject review = reviews.getJSONObject(i);
            boolean sourceReview = "sources".equals(review.getString("mode"));
            LinearLayout detail = new LinearLayout(this);
            detail.setOrientation(LinearLayout.VERTICAL);
            detail.setVisibility(View.GONE);
            button(page, sourceReview ? "Latest web source review" : "Latest claim review",
                () -> detail.setVisibility(detail.getVisibility() == View.VISIBLE ? View.GONE : View.VISIBLE));
            page.addView(detail);
            text(detail, DateUtils.formatDateTime(this, review.getLong("checked_at") * 1000,
                DateUtils.FORMAT_SHOW_DATE | DateUtils.FORMAT_SHOW_TIME | DateUtils.FORMAT_SHOW_YEAR), 15, NOTE, false);
            if (sourceReview) {
                JSONArray sources = review.getJSONArray("sources");
                text(detail, "Checked sources: " + sources.length(), 16, NOTE, false);
                int skipped = review.optInt("skipped");
                if (skipped > 0) text(detail, "Sources still to review: " + skipped, 16, NOTE, false);
                for (int j = 0; j < sources.length(); j++) {
                    JSONObject source = sources.getJSONObject(j);
                    text(detail, source.getString("url"), 16, INK, true).setTextIsSelectable(true);
                    text(detail, knowledgeStatus(source.getString("body_status")), 15, NOTE, false);
                    JSONArray quotes = source.getJSONArray("quotes");
                    for (int q = 0; q < quotes.length(); q++) {
                        JSONObject quote = quotes.getJSONObject(q);
                        text(detail, knowledgeStatus(quote.getString("status")) + " · " + quote.getString("quote"),
                            16, INK, false).setTextIsSelectable(true);
                    }
                }
            } else {
                text(detail, "Pages compared: " + review.getInt("checked"), 16, NOTE, false);
                JSONArray findings = review.getJSONArray("findings");
                if (findings.length() == 0) text(detail, "No unresolved duplicates or conflicts", 16, NOTE, false);
                for (int j = 0; j < findings.length(); j++) {
                    JSONObject item = findings.getJSONObject(j);
                    JSONObject candidate = item.getJSONObject("page");
                    long candidateId = candidate.getLong("id");
                    button(detail, candidate.getString("title"), () -> openKnowledgePage(candidateId, reopen));
                    text(detail, "conflict".equals(item.getString("relation")) ? "Possible conflict" : "Possible duplicate",
                        16, NOTE, true);
                    text(detail, "This page · " + item.getString("subject_claim"), 16, INK, false).setTextIsSelectable(true);
                    text(detail, "Compared page · " + item.getString("candidate_claim"), 16, INK, false).setTextIsSelectable(true);
                    if (canResolve && "conflict".equals(item.getString("relation"))) {
                        JSONObject edit = new JSONObject().put("action", "adopt")
                            .put("checked_at", review.getLong("checked_at")).put("page_id", candidateId)
                            .put("page_revision", candidate.getLong("revision"))
                            .put("subject_claim", item.getString("subject_claim"))
                            .put("candidate_claim", item.getString("candidate_claim"));
                        String comparison = "This page · " + item.getString("subject_claim") + "\n\n"
                            + candidate.getString("title") + " · " + item.getString("candidate_claim");
                        button(detail, "Choose conclusion", () -> new AlertDialog.Builder(this)
                            .setTitle("Choose reviewed conclusion").setMessage(comparison)
                            .setPositiveButton("Use this page", (dialog, which) -> chooseKnowledgeResolution(summary, edit, "this_page", back))
                            .setNeutralButton("Use compared page", (dialog, which) -> chooseKnowledgeResolution(summary, edit, "compared_page", back))
                            .setNegativeButton("Cancel", null).show());
                    }
                }
            }
        }
    }

    private void chooseKnowledgeResolution(JSONObject summary, JSONObject edit, String choice, Runnable back) {
        try {
            saveKnowledgeResolution(summary, new JSONObject(edit.toString()).put("choice", choice), back);
        } catch (JSONException error) { report(error); }
    }

    private static String knowledgeStatus(String status) {
        switch (status) {
            case "unchanged": return "Page matches the saved copy";
            case "changed": return "Page differs from the saved copy";
            case "present": return "Quote found";
            case "missing": return "Quote missing from the full page";
            case "unavailable": return "Page unavailable";
            default: return "Page incomplete. Review manually.";
        }
    }

    private void showKnowledgeEvidence(String run, JSONArray items, String label) throws Exception {
        if (items.length() == 0) return;
        String title = label + " · " + items.length();
        Button toggle = button(page, title, () -> { });
        LinearLayout entries = new LinearLayout(this);
        entries.setOrientation(LinearLayout.VERTICAL);
        entries.setPadding(dp(12), 0, 0, dp(8));
        entries.setVisibility(View.GONE);
        page.addView(entries);
        toggle.setOnClickListener(v -> {
            boolean open = entries.getVisibility() != View.VISIBLE;
            entries.setVisibility(open ? View.VISIBLE : View.GONE);
            toggle.setText(open ? "Hide " + label.toLowerCase(Locale.ROOT) : title);
        });
        for (int i = 0; i < items.length(); i++) {
            JSONObject entry = items.getJSONObject(i);
            String name = entry.getString("name");
            text(entries, name, 15, NOTE, true);
            text(entries, entry.getString("quote"), 17, INK, false).setTextIsSelectable(true);
            if (!entry.isNull("reference")) {
                String ref = entry.getString("reference");
                button(entries, "Open source", () -> openSource(run, ref)).setContentDescription("Open source " + name);
            } else if (!entry.isNull("url")) {
                Uri address = Uri.parse(entry.getString("url"));
                if (address.getHost() != null && ("https".equalsIgnoreCase(address.getScheme()) || "http".equalsIgnoreCase(address.getScheme()))) {
                    button(entries, "Open website", () -> {
                        try { startActivity(new Intent(Intent.ACTION_VIEW, address)); }
                        catch (android.content.ActivityNotFoundException ignored) { message("No browser can open this page."); }
                    }).setContentDescription("Open website " + name);
                }
            }
        }
    }

    private static String knowledgeTags(JSONObject summary) {
        JSONArray tags = summary.optJSONArray("tags");
        if (tags == null) return "";
        List<String> labels = new ArrayList<>();
        for (int i = 0; i < tags.length(); i++) labels.add(tags.optString(i));
        return String.join(", ", labels);
    }

    private void editKnowledge(JSONObject result, Runnable reopen, Runnable back) {
        JSONObject summary = result.optJSONObject("page");
        screen("knowledge-edit", "Edit knowledge page");
        pageBack = reopen;
        button(page, "Back to page", reopen);
        EditText title = input("Title", InputType.TYPE_CLASS_TEXT);
        title.setText(summary.optString("title"));
        EditText notes = input("Notes", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        notes.setMinLines(3);
        notes.setText(result.optString("notes"));
        EditText tags = summary.has("tags") ? input("Tags, separated by commas", InputType.TYPE_CLASS_TEXT) : null;
        if (tags != null) {
            tags.setSingleLine();
            tags.setText(knowledgeTags(summary));
        }
        Button save = primary(page, "Save changes", () -> { });
        save.setOnClickListener(v -> {
            try {
                String label = title.getText().toString().trim();
                if (label.isEmpty()) { title.setError("Enter a title."); return; }
                JSONArray current = result.getJSONArray("links");
                JSONArray links = new JSONArray();
                for (int i = 0; i < current.length(); i++) links.put(current.getJSONObject(i).getLong("id"));
                JSONObject edit = new JSONObject().put("revision", summary.getLong("revision"))
                    .put("title", label).put("notes", notes.getText().toString()).put("links", links);
                if (tags != null) {
                    JSONArray labels = new JSONArray();
                    for (String value : tags.getText().toString().split("[,，]")) {
                        value = value.trim();
                        if (!value.isEmpty()) labels.put(value);
                    }
                    edit.put("tags", labels);
                }
                long id = summary.getLong("id");
                EdgeClient client = edge;
                save.setEnabled(false);
                message("Saving changes…");
                fetch(() -> client.put("knowledge/" + id, edit), updated -> showKnowledgePage(updated, back),
                    () -> save.setEnabled(true), () -> true, error -> {
                        if (error instanceof EdgeClient.Failure && ((EdgeClient.Failure) error).status == 409) {
                            message("This page changed. Copy any unsaved notes before reopening it.");
                        } else report(error);
                    });
            } catch (org.json.JSONException error) { report(error); }
        });
    }

    private void showSchedules(String before, boolean canRemind, boolean canPreview) {
        screen("plans", MobileSheet.t("计划", "Plans"));
        pageBack = before == null ? this::showTasks : () -> showSchedules(null, canRemind, canPreview);
        if (before != null) quiet(page, MobileSheet.t("最新计划", "Latest plans"), () -> showSchedules(null, canRemind, canPreview));
        if (canRemind) primary(page, MobileSheet.t("新建提醒", "New reminder"), () -> editReminder(null, canPreview,
            () -> showSchedules(null, true, canPreview)));
        EdgeClient client = edge;
        message(MobileSheet.t("正在加载计划…", "Loading plans…"));
        fetch(() -> client.get("schedules" + (before == null ? "" : "?before=" + android.net.Uri.encode(before))), result -> {
            message("");
            JSONObject upcoming = result.optJSONObject("upcoming");
            String upcomingId = upcoming == null ? null : EdgeClient.id(upcoming);
            if (upcoming != null) {
                button(page, MobileSheet.t("下一个计划 · ", "Next plan · ") + upcoming.getString("title") + "\n" + planTime(upcoming.getLong("due_at")),
                    () -> showSchedule(upcomingId, canRemind, canPreview, () -> showSchedules(before, canRemind, canPreview)));
            }
            JSONArray items = result.getJSONArray("schedules");
            if (items.length() == 0) text(page, MobileSheet.t("暂无定时计划。", "No plans yet."), 15, NOTE, false);
            for (int i = 0; i < items.length(); i++) {
                JSONObject item = items.getJSONObject(i);
                String id = EdgeClient.id(item);
                if (id.equals(upcomingId)) continue;
                button(page, planTitle(item) + "\n" + planStatus(item),
                    () -> showSchedule(id, canRemind, canPreview, () -> showSchedules(before, canRemind, canPreview)));
            }
            if (!result.isNull("next_before")) {
                String cursor = result.getString("next_before");
                button(page, MobileSheet.t("更早的计划", "Older plans"), () -> showSchedules(cursor, canRemind, canPreview));
            }
        }, null, () -> "plans".equals(currentScreen), error -> {
            message("");
            if (client.isPersonal()) {
                addPluginGuidanceCard(
                    MobileSheet.t("定时任务由我的电脑后台运行", "Scheduled plans run on your computer"),
                    MobileSheet.t("连接你的电脑端 Mocon 后，即可在这里统一管理定时任务、自动汇总与提醒。",
                        "Connect your computer to create and manage automated schedules and reminders here."));
            } else {
                report(error);
            }
        });
    }

    private void addPluginGuidanceCard(String title, String body) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(theme.rounded(this, theme.surface, 18, theme.border));
        card.setPadding(dp(18), dp(18), dp(18), dp(16));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
        lp.topMargin = dp(10);
        page.addView(card, lp);
        text(card, title, 16, INK, true).setPadding(0, 0, 0, dp(6));
        TextView desc = text(card, body, 14, NOTE, false);
        desc.setLineSpacing(dp(3), 1f);
        desc.setPadding(0, 0, 0, dp(14));
        primary(card, MobileSheet.t("连接到我的电脑", "Connect computer"), this::openShared);
    }

    private static String planTitle(JSONObject plan) {
        if (!plan.isNull("name")) return plan.optString("name");
        String prompt = plan.optString("prompt").split("\\R", 2)[0];
        return prompt.length() > 96 ? prompt.substring(0, 96) + "…" : prompt;
    }

    private String planStatus(JSONObject plan) {
        if (plan.isNull("due_at")) return "Finished";
        return (plan.optBoolean("enabled") ? "Next · " : "Paused · ") + planTime(plan.optLong("due_at"));
    }

    private String planTime(long due) {
        return DateUtils.formatDateTime(this, due * 1000,
            DateUtils.FORMAT_SHOW_DATE | DateUtils.FORMAT_SHOW_YEAR | DateUtils.FORMAT_SHOW_TIME);
    }

    private void showSchedule(String id, boolean canRemind, boolean canPreview, Runnable back) {
        screen("plan", "Plan");
        pageBack = back;
        button(page, "Back to plans", back);
        EdgeClient client = edge;
        String path = "schedules/" + id;
        Runnable reload = () -> showSchedule(id, canRemind, canPreview, back);
        message("Loading plan…");
        fetch(() -> client.get(path), plan -> {
            message("");
            String prompt = plan.getString("prompt");
            if (!plan.isNull("name")) {
                text(page, planTitle(plan), 21, INK, true);
                text(page, prompt, 17, INK, false).setTextIsSelectable(true);
            } else {
                text(page, prompt, 21, INK, true).setTextIsSelectable(true);
            }
            text(page, planStatus(plan), 15, NOTE, false);
            if (!plan.isNull("error")) text(page, plan.getString("error"), 15, NOTE, false);
            button(page, "Run history", () -> showScheduleRuns(path, null, false, reload));
            JSONObject review = plan.optJSONObject("knowledge_review");
            if (review != null) {
                long pageId = review.getLong("page_id");
                button(page, "Open knowledge review", () -> openKnowledgePage(pageId, reload));
            }
            if (plan.optBoolean("group_runs") && !plan.isNull("last_task_id")) {
                String taskId = EdgeClient.id(plan, "last_task_id");
                button(page, "Open results conversation", () -> showTask(taskId));
            }
            boolean reminder = plan.optBoolean("reminder");
            String revision = plan.getString("revision");
            if (reminder && canRemind) {
                button(page, "Edit reminder", () -> editReminder(plan, canPreview, reload));
            }
            if (reminder ? canRemind : plan.optBoolean("allow_paired_run")) {
                button(page, reminder ? "Remind now" : "Run now", () -> changeSchedule("POST", path + "/runs", null, revision, result ->
                    showRun(EdgeClient.id(result), "Back to plan", reload)));
            }
            if (!reminder) return;
            if (plan.optBoolean("enabled") || (canRemind && !plan.isNull("due_at"))) {
                boolean active = plan.optBoolean("enabled");
                button(page, active ? "Pause reminder" : "Enable reminder", () -> {
                    try {
                        JSONObject change = new JSONObject().put("action", active ? "pause" : "enable");
                        changeSchedule("PATCH", path, change, revision, result -> reload.run());
                    } catch (org.json.JSONException error) { report(error); }
                });
            }
            button(page, "Delete reminder", () -> new AlertDialog.Builder(this).setTitle("Delete reminder?")
                .setMessage("Previously delivered reminders stay in your task history.")
                .setPositiveButton("Delete", (dialog, which) -> changeSchedule("DELETE", path, null, revision,
                    result -> showSchedules(null, canRemind, canPreview)))
                .setNegativeButton("Cancel", null).show());
        }, null);
    }

    private void showScheduleRuns(String path, String before, boolean failuresOnly, Runnable back) {
        screen("plan-runs", "Run history");
        pageBack = back;
        button(page, "Back to plan", back);
        EdgeClient client = edge;
        message("Loading runs…");
        String cursorQuery = before == null ? "" : "?before=" + android.net.Uri.encode(before);
        String failureQuery = failuresOnly ? (before == null ? "?" : "&") + "failures_only=true" : "";
        fetch(() -> client.get(path + "/runs" + cursorQuery + failureQuery), result -> {
            message("");
            if (result.has("failures_only")) {
                CheckBox filter = new CheckBox(this);
                filter.setText("Only failed runs");
                filter.setTextColor(INK);
                filter.setMinHeight(dp(48));
                filter.setChecked(failuresOnly);
                filter.setOnCheckedChangeListener((button, checked) -> showScheduleRuns(path, null, checked, back));
                page.addView(filter);
            }
            if (before != null) button(page, "Latest runs", () -> showScheduleRuns(path, null, failuresOnly, back));
            JSONArray runs = result.getJSONArray("runs");
            if (runs.length() == 0) {
                text(page, failuresOnly ? "No failed runs on this page." : "No runs on this page.", 17, NOTE, false);
            }
            for (int i = 0; i < runs.length(); i++) {
                JSONObject run = runs.getJSONObject(i);
                String id = EdgeClient.id(run);
                String date = run.isNull("started_at") ? "" : " · " + DateUtils.formatDateTime(this,
                    run.getLong("started_at") * 1000, DateUtils.FORMAT_SHOW_DATE | DateUtils.FORMAT_SHOW_TIME);
                long ms = run.optLong("duration_ms", -1);
                String duration = ms < 0 ? "" : " · " + (ms < 1000 ? ms + " ms"
                    : String.format(Locale.getDefault(), "%.1f s", ms / 1000.0));
                String trigger = "retry".equals(run.optString("trigger")) ? "Retry · " : "";
                button(page, trigger + run.getString("status").replace('_', ' ') + date + duration,
                    () -> showRun(id, "Back to run history", () -> showScheduleRuns(path, before, failuresOnly, back)));
                if (!run.isNull("error")) {
                    TextView reason = text(page, run.getString("error"), 14, NOTE, false);
                    reason.setMaxLines(2);
                    reason.setEllipsize(TextUtils.TruncateAt.END);
                }
            }
            if (!result.isNull("next_before")) {
                String cursor = result.getString("next_before");
                button(page, "Older runs", () -> showScheduleRuns(path, cursor, failuresOnly, back));
            }
        }, null);
    }

    private void changeSchedule(String method, String path, JSONObject data, String revision, Outcome<JSONObject> done) {
        if (savingSchedule) return;
        EdgeClient client = edge;
        // ponytail: keep the latest attempted write until it succeeds. Persist it if retries must survive app restarts.
        String request = client.deviceId + "\n" + method + "\n" + path + "\n" + revision + "\n" + data;
        if (!request.equals(pendingScheduleRequest)) {
            pendingScheduleRequest = request;
            pendingScheduleKey = UUID.randomUUID().toString();
        }
        String key = pendingScheduleKey;
        savingSchedule = true;
        message("Saving plan…");
        fetch(() -> {
            try { return client.changeSchedule(method, path, data, key, revision); }
            finally { main.post(() -> savingSchedule = false); }
        }, result -> {
            pendingScheduleRequest = null;
            pendingScheduleKey = null;
            done.done(result);
        }, null, () -> key.equals(pendingScheduleKey), error -> {
            if (error instanceof EdgeClient.Failure && ((EdgeClient.Failure) error).status == 412) {
                message("This plan changed on your home node. Go back to review the latest version.");
            } else report(error);
        });
    }

    private enum Repeat {
        ONCE("Once"), INTERVAL("Fixed interval"), WEEKLY("Weekly"), MONTHLY("Monthly");

        final String label;
        Repeat(String label) { this.label = label; }
    }

    private static final class ReminderTime {
        LocalDate date;
        LocalTime time;
        Repeat repeat;
        boolean[] weekdays = new boolean[7];
    }

    private void editReminder(JSONObject plan, boolean canPreview, Runnable back) {
        screen("reminder", plan == null ? "New reminder" : "Edit reminder");
        pageBack = back;
        button(page, plan == null ? "Back to plans" : "Back to plan", back);
        EditText prompt = input("Reminder", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        prompt.setMinLines(2);
        if (plan != null) prompt.setText(plan.optString("prompt"));

        ZoneId localZone = ZoneId.systemDefault();
        LocalDateTime initial = plan == null || plan.isNull("due_at")
            ? LocalDateTime.now().plusHours(1).withSecond(0).withNano(0)
            : LocalDateTime.ofInstant(Instant.ofEpochSecond(plan.optLong("due_at")), localZone);
        ReminderTime draft = new ReminderTime();
        draft.date = initial.toLocalDate();
        draft.time = initial.toLocalTime();
        JSONObject calendar = plan == null ? null : plan.optJSONObject("calendar");
        long every = plan == null ? 0 : plan.optLong("interval_seconds");
        draft.repeat = calendar == null ? (every > 0 ? Repeat.INTERVAL : Repeat.ONCE)
            : (calendar.has("month_day") ? Repeat.MONTHLY : Repeat.WEEKLY);
        if (calendar != null) draft.time = LocalTime.parse(calendar.optString("time"));
        draft.weekdays[draft.date.getDayOfWeek().getValue() - 1] = true;
        JSONArray days = calendar == null ? null : calendar.optJSONArray("weekdays");
        if (days != null) {
            draft.weekdays = new boolean[7];
            for (int i = 0; i < days.length(); i++) {
                int day = days.optInt(i);
                if (day >= 1 && day <= 7) draft.weekdays[day - 1] = true;
            }
        }

        Button repeat = button(page, "", () -> { });
        Button date = button(page, "", () -> { });
        Button time = button(page, "", () -> { });
        LinearLayout intervalFields = new LinearLayout(this);
        intervalFields.setOrientation(LinearLayout.VERTICAL);
        page.addView(intervalFields);
        EditText interval = input(intervalFields, "Interval in seconds", InputType.TYPE_CLASS_NUMBER);
        interval.setText(Long.toString(every > 0 ? every : 3600));
        LinearLayout calendarFields = new LinearLayout(this);
        calendarFields.setOrientation(LinearLayout.VERTICAL);
        page.addView(calendarFields);
        EditText zone = input(calendarFields, "Time zone", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        zone.setText(calendar == null ? localZone.getId() : calendar.optString("timezone", localZone.getId()));
        Button weekly = button(calendarFields, "", () -> { });
        LinearLayout monthFields = new LinearLayout(this);
        monthFields.setOrientation(LinearLayout.VERTICAL);
        calendarFields.addView(monthFields);
        EditText monthDay = input(monthFields, "Day of month (1–31)", InputType.TYPE_CLASS_NUMBER);
        monthDay.setText(Integer.toString(calendar == null ? draft.date.getDayOfMonth() : calendar.optInt("month_day", draft.date.getDayOfMonth())));
        text(monthFields, "Short months use the last day.", 14, NOTE, false);
        if (canPreview) {
            Button preview = button(calendarFields, "Preview trigger times", () -> { });
            EdgeClient client = edge;
            preview.setOnClickListener(v -> {
                JSONObject rule;
                try { rule = reminderCalendar(draft, zone, monthDay); }
                catch (org.json.JSONException error) { report(error); return; }
                if (rule == null) return;
                preview.setEnabled(false);
                fetch(() -> client.post("schedules/preview", rule, UUID.randomUUID().toString()), result -> {
                    JSONArray occurrences = result.getJSONArray("occurrences");
                    List<String> times = new ArrayList<>();
                    for (int i = 0; i < occurrences.length(); i++) {
                        times.add(occurrences.getJSONObject(i).getString("local_time"));
                    }
                    new AlertDialog.Builder(this).setTitle("Next three triggers")
                        .setMessage(rule.getString("timezone") + "\n" + String.join("\n", times))
                        .setPositiveButton("OK", null).show();
                }, () -> preview.setEnabled(true), () -> client == edge);
            });
        }
        String[] names = new String[7];
        for (int index = 0; index < names.length; index++) {
            names[index] = DayOfWeek.of(index + 1).getDisplayName(TextStyle.SHORT, Locale.getDefault());
        }
        Runnable update = () -> {
            boolean byCalendar = draft.repeat == Repeat.WEEKLY || draft.repeat == Repeat.MONTHLY;
            repeat.setText("Repeats · " + draft.repeat.label);
            date.setText("Date · " + draft.date.format(DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM)));
            time.setText("Time · " + draft.time.format(DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT)));
            date.setVisibility(byCalendar ? View.GONE : View.VISIBLE);
            intervalFields.setVisibility(draft.repeat == Repeat.INTERVAL ? View.VISIBLE : View.GONE);
            calendarFields.setVisibility(byCalendar ? View.VISIBLE : View.GONE);
            weekly.setVisibility(draft.repeat == Repeat.WEEKLY ? View.VISIBLE : View.GONE);
            monthFields.setVisibility(draft.repeat == Repeat.MONTHLY ? View.VISIBLE : View.GONE);
            List<String> selected = new ArrayList<>();
            for (int i = 0; i < names.length; i++) if (draft.weekdays[i]) selected.add(names[i]);
            weekly.setText(selected.isEmpty() ? "Choose weekdays" : "Days · " + String.join(", ", selected));
        };
        repeat.setOnClickListener(v -> {
            Repeat[] rules = Repeat.values();
            String[] labels = new String[rules.length];
            for (int i = 0; i < rules.length; i++) labels[i] = rules[i].label;
            new AlertDialog.Builder(this).setTitle("Repeat reminder")
                .setSingleChoiceItems(labels, draft.repeat.ordinal(), (dialog, index) -> {
                    draft.repeat = rules[index];
                    update.run();
                    dialog.dismiss();
                }).setNegativeButton("Cancel", null).show();
        });
        date.setOnClickListener(v -> new DatePickerDialog(this, (view, year, month, day) -> {
            draft.date = LocalDate.of(year, month + 1, day);
            update.run();
        }, draft.date.getYear(), draft.date.getMonthValue() - 1, draft.date.getDayOfMonth()).show());
        time.setOnClickListener(v -> new TimePickerDialog(this, (view, hour, minute) -> {
            draft.time = LocalTime.of(hour, minute);
            update.run();
        }, draft.time.getHour(), draft.time.getMinute(), android.text.format.DateFormat.is24HourFormat(this)).show());
        weekly.setOnClickListener(v -> {
            boolean[] selection = draft.weekdays.clone();
            new AlertDialog.Builder(this).setTitle("Repeat on")
                .setMultiChoiceItems(names, selection, (dialog, index, selected) -> selection[index] = selected)
                .setPositiveButton("Done", (dialog, which) -> { draft.weekdays = selection; update.run(); })
                .setNegativeButton("Cancel", null).show();
        });
        update.run();
        primary(page, "Save reminder", () -> {
            try {
                String content = prompt.getText().toString().trim();
                if (content.isEmpty()) { prompt.setError("Enter the reminder text."); return; }
                JSONObject settings = new JSONObject().put("prompt", content).put("reminder", true);
                if (draft.repeat == Repeat.WEEKLY || draft.repeat == Repeat.MONTHLY) {
                    JSONObject rule = reminderCalendar(draft, zone, monthDay);
                    if (rule == null) return;
                    settings.put("calendar", rule);
                } else {
                    LocalDateTime selected = draft.date.atTime(draft.time);
                    boolean sameDue = calendar == null && plan != null && !plan.isNull("due_at") && selected.equals(initial);
                    settings.put("due_at", sameDue ? plan.getLong("due_at") : selected.atZone(localZone).toEpochSecond());
                    if (draft.repeat == Repeat.INTERVAL) {
                        long seconds = Long.parseLong(interval.getText().toString().trim());
                        if (seconds < 1) { interval.setError("Use a positive interval."); return; }
                        settings.put("interval_seconds", seconds);
                    }
                }
                if (plan == null) changeSchedule("POST", "schedules", settings, null, result -> back.run());
                else changeSchedule("PATCH", "schedules/" + EdgeClient.id(plan),
                    new JSONObject().put("action", "replace").put("settings", settings), plan.getString("revision"), result -> back.run());
            } catch (NumberFormatException error) { interval.setError("Use a positive whole number of seconds."); }
            catch (org.json.JSONException error) { report(error); }
        });
    }

    private JSONObject reminderCalendar(ReminderTime draft, EditText zone, EditText monthDay) throws org.json.JSONException {
        String timezone = zone.getText().toString().trim();
        try { ZoneId.of(timezone); }
        catch (java.time.DateTimeException error) {
            zone.setError("Enter a valid time zone, such as Asia/Shanghai.");
            return null;
        }
        JSONObject rule = new JSONObject().put("timezone", timezone)
            .put("time", draft.time.format(DateTimeFormatter.ofPattern("HH:mm", Locale.ROOT)));
        if (draft.repeat == Repeat.WEEKLY) {
            JSONArray chosen = new JSONArray();
            for (int i = 0; i < draft.weekdays.length; i++) if (draft.weekdays[i]) chosen.put(i + 1);
            if (chosen.length() == 0) { message("Choose at least one weekday."); return null; }
            return rule.put("weekdays", chosen);
        }
        try {
            int day = Integer.parseInt(monthDay.getText().toString().trim());
            if (day >= 1 && day <= 31) return rule.put("month_day", day);
        } catch (NumberFormatException ignored) { }
        monthDay.setError("Choose a day from 1 to 31.");
        return null;
    }

    private String pushLabel(EdgeClient client) {
        return client.deviceId.equals(TaskPush.device(this)) ? "Disable system notifications" : "Enable system notifications";
    }

    private void requestTaskPush(EdgeClient client, Button control) {
        boolean enable = !client.deviceId.equals(TaskPush.device(this));
        if (enable && Build.VERSION.SDK_INT >= 33
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            pushPermissionClient = client;
            pushPermissionButton = control;
            requestPermissions(new String[] { Manifest.permission.POST_NOTIFICATIONS }, ALLOW_TASK_PUSH);
            return;
        }
        changeTaskPush(client, control, enable);
    }

    @Override public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(code, permissions, results);
        if (code == ALLOW_VOICE_INPUT) {
            Runnable pending = pendingVoiceStart;
            pendingVoiceStart = null;
            if (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) {
                if (pending != null) pending.run();
            } else {
                message("Allow microphone access in Android settings for voice input.");
            }
            return;
        }
        if (code != ALLOW_TASK_PUSH) return;
        EdgeClient client = pushPermissionClient;
        Button control = pushPermissionButton;
        pushPermissionClient = null;
        pushPermissionButton = null;
        if (client == null || client != edge || control == null || !control.isAttachedToWindow()) return;
        if (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) {
            changeTaskPush(client, control, true);
        } else message("Allow task notifications in Android settings.");
    }

    private void changeTaskPush(EdgeClient client, Button control, boolean enable) {
        control.setEnabled(false);
        fetch(() -> {
            TaskPush.configure(getApplicationContext(), client, enable);
            return null;
        }, ignored -> message(""), () -> {
            control.setText(pushLabel(client));
            control.setEnabled(true);
        }, () -> edge == client && control.isAttachedToWindow(), this::report);
    }

    private void showNotifications(String before, JSONObject capabilities, boolean pendingOnly) {
        screen("notifications", "Notifications");
        EdgeClient client = edge;
        button(page, "All tasks", this::showTasks);
        if (FcmService.AVAILABLE && (capabilities.optBoolean("fcm_notifications") || client.deviceId.equals(TaskPush.device(this)))) {
            Button control = button(page, pushLabel(client), () -> { });
            control.setOnClickListener(view -> requestTaskPush(client, control));
        }
        if (capabilities.optBoolean("pending_notification_inbox")) {
            button(page, pendingOnly ? "Show all notifications" : "Show pending only",
                () -> showNotifications(null, capabilities, !pendingOnly));
        }
        Button refresh = button(page, before == null ? "Refresh" : "Latest notifications",
            () -> showNotifications(null, capabilities, pendingOnly));
        refresh.setEnabled(false);
        message("Loading notifications…");
        fetch(() -> client.notifications(before, capabilities.optBoolean("failure_notifications"), pendingOnly), result -> {
            message("");
            JSONArray notices = result.getJSONArray("notifications");
            if (notices.length() == 0) text(page, pendingOnly ? "Nothing needs your input." : "No notifications yet.", 17, NOTE, false);
            for (int i = 0; i < notices.length(); i++) {
                JSONObject item = notices.getJSONObject(i);
                String run = EdgeClient.id(item, "run_id");
                boolean waiting = item.has("question_id");
                boolean failed = item.has("failed_at");
                long time = item.getLong(waiting ? "created_at" : failed ? "failed_at" : "completed_at");
                String kind = pendingOnly ? "Needs your input" : waiting ? "Input requested" : failed ? "Failed" : "Completed";
                String date = DateUtils.formatDateTime(this, time * 1000,
                    DateUtils.FORMAT_SHOW_DATE | DateUtils.FORMAT_ABBREV_MONTH | DateUtils.FORMAT_SHOW_TIME);
                String title = item.optString("title", "Untitled task");
                Button row = button(page, title,
                    () -> showRun(run, "Back to notifications", () -> showNotifications(before, capabilities, pendingOnly)));
                SpannableStringBuilder label = new SpannableStringBuilder(title).append('\n').append(kind).append(" · ").append(date);
                label.setSpan(new StyleSpan(Typeface.BOLD), 0, title.length(), SpannableStringBuilder.SPAN_EXCLUSIVE_EXCLUSIVE);
                label.setSpan(new RelativeSizeSpan(0.85f), title.length() + 1, label.length(), SpannableStringBuilder.SPAN_EXCLUSIVE_EXCLUSIVE);
                label.setSpan(new ForegroundColorSpan(NOTE), title.length() + 1, label.length(), SpannableStringBuilder.SPAN_EXCLUSIVE_EXCLUSIVE);
                row.setText(label);
                row.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
                row.setMinHeight(dp(60));
                row.setPadding(dp(12), dp(8), dp(12), dp(8));
                row.setStateListAnimator(null);
                row.setBackground(new RippleDrawable(ColorStateList.valueOf(theme.rippleAccent),
                    theme.rounded(this, theme.surface, 16, BORDER), new ColorDrawable(0xffffffff)));
            }
            if (!result.isNull("next_before")) {
                String older = result.getString("next_before");
                button(page, "Older notifications", () -> showNotifications(older, capabilities, pendingOnly));
            }
        }, () -> refresh.setEnabled(true));
    }

    private void loadPhotoRequests() {
        if (!foreground || photoInbox == null || edge == null) return;
        main.removeCallbacks(refreshPhotos);
        EdgeClient client = edge;
        fetch(() -> {
            JSONArray capture = new JSONArray();
            try { capture = client.get("capture/requests").getJSONArray("requests"); }
            catch (EdgeClient.Failure error) {
                if (error.status != 404 && error.status != 403) throw error;
                try { capture = client.get("camera/requests").getJSONArray("requests"); }
                catch (EdgeClient.Failure legacy) {
                    if (legacy.status != 404) throw legacy;
                }
            }
            JSONObject byocInbox = new JSONObject();
            try { byocInbox = client.mobileInbox(); }
            catch (EdgeClient.Failure ignored) { }
            return new JSONObject().put("capture", capture).put("byoc", byocInbox);
        }, combined -> {
            String fingerprint = combined.toString();
            if (fingerprint.equals(photosFingerprint)) return;
            photosFingerprint = fingerprint;
            photoInbox.removeAllViews();
            JSONObject byoc = combined.optJSONObject("byoc");
            if (byoc != null) {
                JSONArray knocks = byoc.optJSONArray("pending_device_knocks");
                if (knocks != null) {
                    for (int k = 0; k < knocks.length(); k++) {
                        JSONObject knock = knocks.getJSONObject(k);
                        String knockId = knock.getString("knock_id");
                        String devName = knock.optString("display_name", "New device");
                        String phrase = knock.optString("visual_phrase", "");
                        LinearLayout card = new LinearLayout(this);
                        card.setOrientation(LinearLayout.VERTICAL);
                        card.setBackground(surface(WHITE, 16, BORDER));
                        card.setPadding(dp(14), dp(12), dp(14), dp(12));
                        LinearLayout.LayoutParams cardLp = new LinearLayout.LayoutParams(-1, -2);
                        cardLp.topMargin = dp(10);
                        photoInbox.addView(card, cardLp);
                        text(card, "Device knock · " + devName, 15, INK, true);
                        text(card, "Confirm phrase: " + phrase, 14, ACTION, true);
                        LinearLayout actions = new LinearLayout(this);
                        actions.setOrientation(LinearLayout.HORIZONTAL);
                        card.addView(actions);
                        Button approveBtn = button(actions, "Approve", () -> decideMobileKnock(client, knockId, true));
                        LinearLayout.LayoutParams aLp = new LinearLayout.LayoutParams(0, -2, 1);
                        aLp.rightMargin = dp(8);
                        approveBtn.setLayoutParams(aLp);
                        Button denyBtn = quiet(actions, "Deny", () -> decideMobileKnock(client, knockId, false));
                        denyBtn.setLayoutParams(new LinearLayout.LayoutParams(0, -2, 1));
                    }
                }
                JSONArray approvals = byoc.optJSONArray("pending_approvals");
                if (approvals != null) {
                    for (int a = 0; a < approvals.length(); a++) {
                        JSONObject item = approvals.getJSONObject(a);
                        long approvalId = item.getLong("id");
                        String action = item.optString("action", "High-impact operation");
                        LinearLayout card = new LinearLayout(this);
                        card.setOrientation(LinearLayout.VERTICAL);
                        card.setBackground(surface(WHITE, 16, BORDER));
                        card.setPadding(dp(14), dp(12), dp(14), dp(12));
                        LinearLayout.LayoutParams cardLp = new LinearLayout.LayoutParams(-1, -2);
                        cardLp.topMargin = dp(10);
                        photoInbox.addView(card, cardLp);
                        text(card, "HITL Approval #" + approvalId + " · " + action, 15, INK, true);
                        LinearLayout actions = new LinearLayout(this);
                        actions.setOrientation(LinearLayout.HORIZONTAL);
                        card.addView(actions);
                        Button approveBtn = button(actions, "Approve", () -> decideMobileHitl(client, approvalId, true));
                        LinearLayout.LayoutParams aLp = new LinearLayout.LayoutParams(0, -2, 1);
                        aLp.rightMargin = dp(8);
                        approveBtn.setLayoutParams(aLp);
                        Button denyBtn = quiet(actions, "Block", () -> decideMobileHitl(client, approvalId, false));
                        denyBtn.setLayoutParams(new LinearLayout.LayoutParams(0, -2, 1));
                    }
                }
            }
            JSONArray requests = combined.getJSONArray("capture");
            for (int n = 0; n < requests.length(); n++) {
                JSONObject request = requests.getJSONObject(n);
                String label = isRecording(request) ? "Recording requested · " : "Photo requested · ";
                button(photoInbox, label + request.optString("title"), () -> openCaptureRequest(request));
            }
        }, () -> { if (foreground && photoInbox != null) main.postDelayed(refreshPhotos, 4000); });
    }

    private void decideMobileKnock(EdgeClient client, String knockId, boolean approve) {
        fetch(() -> client.respondMobileInbox(new JSONObject().put("knock_id", knockId).put("approve", approve)),
            ignored -> {
                photosFingerprint = "";
                message(approve ? "Approved new device." : "Denied device knock.");
                loadPhotoRequests();
            }, null);
    }

    private void decideMobileHitl(EdgeClient client, long approvalId, boolean approve) {
        fetch(() -> client.respondMobileInbox(new JSONObject().put("approval_id", approvalId).put("approve", approve)),
            ignored -> {
                photosFingerprint = "";
                message(approve ? "Approved operation #" + approvalId : "Blocked operation #" + approvalId);
                loadPhotoRequests();
            }, null);
    }

    private static boolean isRecording(JSONObject request) {
        return "recording".equals(request.optString("kind"));
    }

    private File captureFile(String id, boolean recording) throws IOException {
        return recording ? RecordRequestActivity.recordingFile(this, id) : ScanInvitationActivity.photoFile(this, id);
    }

    private void openCaptureRequest(JSONObject request) {
        openCaptureRequest(request, false);
    }

    private void openCaptureRequest(JSONObject request, boolean startNow) {
        try {
            String id = EdgeClient.id(request);
            String run = request.getString("run_id");
            String task = request.getString("task_id");
            if (!run.matches("[a-f0-9]{32}") || !task.matches("[a-f0-9]{32}")
                || edge == null || !edge.deviceId.equals(request.optString("target")) || uploadingPhoto) return;
            boolean recording = isRecording(request);
            String medium = recording ? "recording" : "photo";
            String endpoint = "runs/" + run + (recording ? "/microphone/" : "/camera/") + id;
            File file = captureFile(id, recording);
            boolean saved = file.isFile();
            String purpose = recording ? "\n\nRecord up to 15 seconds. Your home node transcribes it after you choose Send recording."
                : "\n\nThe photo will be attached to this run when you choose Send photo.";
            Runnable capture = () -> {
                if (saved) { deliverCapture(request); return; }
                captureRequest = request;
                captureHome = edge.home;
                captureDevice = edge.deviceId;
                if (recording) {
                    startActivityForResult(new Intent(this, RecordRequestActivity.class)
                        .putExtra(RecordRequestActivity.REQUEST, id), TAKE_RECORDING);
                } else {
                    startActivityForResult(new Intent(this, ScanInvitationActivity.class)
                        .putExtra(ScanInvitationActivity.PHOTO_REQUEST, id), TAKE_PHOTO);
                }
            };
            if (startNow) { capture.run(); return; }
            new AlertDialog.Builder(this).setTitle(recording ? "Recording requested by your home node" : "Photo requested by your home node")
                .setMessage(request.optString("purpose") + purpose)
                .setPositiveButton(saved ? "Retry sending " + medium : recording ? "Open recorder" : "Open camera",
                    (dialog, which) -> capture.run())
                .setNeutralButton("Decline request", (dialog, which) -> {
                    EdgeClient client = edge;
                    fetch(() -> client.post(endpoint + "/cancel", new JSONObject(), UUID.randomUUID().toString()),
                        result -> {
                            file.delete();
                            if (photoInbox != null) loadPhotoRequests();
                            else if (run.equals(activeRun)) renderRun(result);
                        }, null);
                })
                .setNegativeButton("Close", null).show();
        } catch (Exception error) { report(error); }
    }

    private void deliverCapture(JSONObject request) {
        if (uploadingPhoto || edge == null || !edge.deviceId.equals(request.optString("target"))) return;
        String id = request.optString("id");
        String run = request.optString("run_id");
        if (!id.matches("[a-f0-9]{32}") || !run.matches("[a-f0-9]{32}")) return;
        EdgeClient client = edge;
        boolean recording = isRecording(request);
        uploadingPhoto = true;
        message(recording ? "Sending recording for local transcription" : "Sending photo to your home node");
        fetch(() -> {
            File file = captureFile(id, recording);
            try (InputStream input = new FileInputStream(file); ByteArrayOutputStream bytes = new ByteArrayOutputStream()) {
                byte[] buffer = new byte[8192];
                int read;
                while ((read = input.read(buffer)) != -1) {
                    if (bytes.size() + read > (recording ? RecordRequestActivity.WAVE_LIMIT : ScanInvitationActivity.PHOTO_LIMIT)) {
                        throw new IOException(recording ? "Recording is too long." : "Photo is too large.");
                    }
                    bytes.write(buffer, 0, read);
                }
                JSONObject data = new JSONObject().put(recording ? "wav_base64" : "jpeg_base64",
                    Base64.encodeToString(bytes.toByteArray(), Base64.NO_WRAP));
                JSONObject result = recording
                    ? client.sendRecording("runs/" + run + "/microphone/" + id + "/recording", data, "phone-recording-" + id)
                    : client.post("runs/" + run + "/camera/" + id + "/photo", data, "phone-photo-" + id);
                file.delete();
                return result;
            } catch (EdgeClient.Failure error) {
                if (error.status == 404 || error.status == 401) file.delete();
                throw error;
            } finally { main.post(() -> uploadingPhoto = false); }
        }, result -> {
            if (EdgeClient.id(result).equals(activeRun)) renderRun(result);
            else showRun(result.getString("task_id"), EdgeClient.id(result));
            message(recording ? "Transcript attached. Continue the run when ready." : "Photo attached. Continue the run when ready.");
        }, null);
    }

    private void showTask(String id) {
        showConversation(id);
    }

    private void showConversationOutline(String task, String query, String before) {
        screen("conversation-outline", "Conversation outline", "Back to session", () -> showTask(task));
        pageBack = () -> showTask(task);
        TextView label = text(page, "Filter prompts", 15, INK, true);
        EditText search = input("Search prompts", InputType.TYPE_CLASS_TEXT);
        search.setId(View.generateViewId());
        label.setLabelFor(search.getId());
        search.setText(query);
        button(page, "Search", () -> showConversationOutline(task, search.getText().toString().trim(), null));
        if (before != null) button(page, "Latest prompts", () -> showConversationOutline(task, query, null));
        String path = "tasks/" + task + "/outline?q=" + android.net.Uri.encode(query)
            + (before == null ? "" : "&before=" + android.net.Uri.encode(before));
        EdgeClient client = edge;
        message("Loading prompts…");
        fetch(() -> client.get(path), result -> {
            message("");
            JSONArray turns = result.getJSONArray("turns");
            if (turns.length() == 0) text(page, "No matching prompts.", 15, NOTE, false);
            for (int i = 0; i < turns.length(); i++) {
                JSONObject turn = turns.getJSONObject(i);
                String run = EdgeClient.id(turn, "run_id");
                button(page, turn.getString("preview"), () -> showRun(run, "Back to outline",
                    () -> showConversationOutline(task, query, before)));
            }
            if (!result.isNull("next_before")) {
                String next = EdgeClient.id(result, "next_before");
                button(page, "Earlier prompts", () -> showConversationOutline(task, query, next));
            }
        }, null);
    }

    private final class Conversation {
        final ScrollView scroll;
        final TextView title;
        final ImageButton options;
        final ImageButton workspace;
        final Button older;
        final LinearLayout earlier;
        final LinearLayout summaries;
        final LinearLayout latest;
        String task;
        String previous;
        String before;
        String fingerprint;
        String autoReadRun;
        Consumer<JSONObject> branchDraft;
        boolean paging;
        boolean following;

        Conversation(String task) {
            this.task = task;
            scroll = screen("thread", task == null ? MobileSheet.t("新对话", "New task") : "Mocon",
                MobileSheet.t("返回任务", "Tasks"), MainActivity.this::showTasks);
            title = headingTitle;
            LinearLayout rightCapsule = floatingCapsule(headingBar);
            capsuleIconButton(rightCapsule, MobileSheet.t("历史记录", "Task history"), R.drawable.ic_menu, MainActivity.this::openTaskDrawer);
            capsuleIconButton(rightCapsule, MobileSheet.t("新对话", "New task"), R.drawable.ic_new_chat, () -> showConversation(null));
            options = capsuleIconButton(rightCapsule, MobileSheet.t("更多选项", "Task options"), R.drawable.ic_more, () -> { });
            options.setVisibility(View.GONE);
            workspace = null;
            scroll.setOnScrollChangeListener((v, sx, sy, oldX, oldY) -> {
                if (threadScrollDown != null) {
                    boolean show = scroll.getChildAt(0).getHeight() - sy - scroll.getHeight() > dp(120);
                    threadScrollDown.setVisibility(show ? View.VISIBLE : View.GONE);
                }
            });
            older = quiet(page, "Earlier messages", () -> loadEarlier(this));
            older.setVisibility(View.GONE);
            earlier = threadSection(page);
            summaries = threadSection(page);
            latest = threadSection(page);
            if (task == null) {
                latest.setLayoutParams(new LinearLayout.LayoutParams(-1, 0, 1));
                latest.setGravity(Gravity.CENTER);
                ImageView mark = new ImageView(MainActivity.this);
                mark.setImageResource(R.drawable.ic_mocon_brand);
                mark.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
                latest.addView(mark, new LinearLayout.LayoutParams(dp(64), dp(64)));
                TextView greeting = text(latest,
                    MobileSheet.t("今天想处理什么？", "What are we working on?"), 24, INK, true);
                greeting.setGravity(Gravity.CENTER);
                greeting.setPadding(0, dp(16), 0, dp(4));
                if (Build.VERSION.SDK_INT >= 28) greeting.setAccessibilityHeading(true);
                text(latest, edge.isPersonal()
                    ? MobileSheet.t("手机端侧隐私工作区", "Private on-device workspace")
                    : MobileSheet.t("共享工作区 · 我的电脑", "Shared workspace · My computer"), 13, NOTE, false)
                    .setGravity(Gravity.CENTER);
                if (edge.isPersonal() && !local.hasModel()) {
                    LinearLayout guide = new LinearLayout(MainActivity.this);
                    guide.setOrientation(LinearLayout.VERTICAL);
                    guide.setBackground(theme.rounded(MainActivity.this, theme.surface, 18, theme.border));
                    guide.setPadding(dp(16), dp(14), dp(16), dp(12));
                    LinearLayout.LayoutParams glp = new LinearLayout.LayoutParams(-1, -2);
                    glp.topMargin = dp(20);
                    latest.addView(guide, glp);
                    text(guide, MobileSheet.t("尚未配置本地离线模型", "No offline model ready yet"), 15, INK, true)
                        .setPadding(0, 0, 0, dp(4));
                    text(guide, MobileSheet.t("导入轻量 GGUF 模型即可在手机本地对话，或直接连接你的电脑。",
                        "Import a compact GGUF model for offline chat, or connect your computer."), 13, NOTE, false)
                        .setPadding(0, 0, 0, dp(12));
                    primary(guide, MobileSheet.t("导入离线模型 (GGUF)", "Import offline model"), MainActivity.this::pickModel);
                    button(guide, MobileSheet.t("连接到我的电脑", "Connect computer"), MainActivity.this::openShared);
                }
            }
        }

        boolean nearEnd() {
            return following || scroll.getChildAt(0).getHeight() - scroll.getScrollY() - scroll.getHeight() < dp(80);
        }

        void toEnd() {
            if (following) return;
            following = true;
            afterLayout(() -> {
                following = false;
                scroll.scrollTo(0, scroll.getChildAt(0).getHeight());
            });
        }

        void afterLayout(Runnable update) {
            scroll.getViewTreeObserver().addOnPreDrawListener(new android.view.ViewTreeObserver.OnPreDrawListener() {
                @Override public boolean onPreDraw() {
                    scroll.getViewTreeObserver().removeOnPreDrawListener(this);
                    if (conversation == Conversation.this) update.run();
                    return true;
                }
            });
            scroll.invalidate();
        }
    }

    private LinearLayout threadSection(LinearLayout parent) {
        LinearLayout section = new LinearLayout(this);
        section.setOrientation(LinearLayout.VERTICAL);
        parent.addView(section, new LinearLayout.LayoutParams(-1, -2));
        return section;
    }

    private void showConversation(String task) {
        Conversation thread = new Conversation(task);
        conversation = thread;
        addComposer(thread);
        if (task != null) watchConversation(thread);
    }

    private void watchConversation(Conversation thread) {
        EdgeClient client = edge;
        String id = thread.task;
        if (sessionWatch != null) {
            page.removeView(sessionWatch.refresh);
        }
        SessionWatch watch = watchSession(id, () -> client.get("tasks/" + id), result -> {
            JSONObject seed = result.optJSONObject("branch_draft");
            if (seed != null && thread.branchDraft != null) thread.branchDraft.accept(seed);
            thread.branchDraft = null;
            JSONObject task = result.getJSONObject("task");
            String title = task.optString("title", "Untitled task");
            boolean pinned = task.optBoolean("pinned");
            boolean archived = task.optBoolean("archived");
            thread.title.setText(title);
            if (thread.workspace != null) thread.workspace.setVisibility(View.GONE);
            boolean editable = result.optBoolean("editable");
            boolean exportable = result.optBoolean("library_site_export");
            boolean outline = result.optBoolean("conversation_outline");
            thread.options.setVisibility(editable || exportable || outline ? View.VISIBLE : View.GONE);
            thread.options.setOnClickListener(view -> {
                PopupMenu menu = new PopupMenu(this, view);
                if (outline) menu.getMenu().add("Conversation outline").setOnMenuItemClickListener(item -> {
                    showConversationOutline(id, "", null);
                    return true;
                });
                if (editable) {
                    menu.getMenu().add("Rename").setOnMenuItemClickListener(item -> {
                        renameTask(id, title);
                        return true;
                    });
                    menu.getMenu().add(pinned ? "Unpin" : "Pin").setOnMenuItemClickListener(item -> {
                        updateTask(id, "pinned", !pinned, thread.options);
                        return true;
                    });
                    menu.getMenu().add(archived ? "Restore" : "Archive").setOnMenuItemClickListener(item -> {
                        updateTask(id, "archived", !archived, thread.options);
                        return true;
                    });
                }
                if (exportable) menu.getMenu().add("Save offline HTML").setOnMenuItemClickListener(item -> {
                    chooseLibrarySiteDestination(id);
                    return true;
                });
                menu.show();
            });
            JSONArray runs = result.getJSONArray("runs");
            boolean follow = thread.fingerprint == null || thread.nearEnd();
            thread.earlier.removeAllViews();
            thread.before = result.isNull("next_before") ? null : EdgeClient.id(result, "next_before");
            thread.older.setVisibility(thread.before == null ? View.GONE : View.VISIBLE);
            JSONArray older = new JSONArray();
            for (int i = 1; i < runs.length(); i++) older.put(runs.getJSONObject(i));
            String fingerprint = older.toString();
            if (!fingerprint.equals(thread.fingerprint)) {
                thread.summaries.removeAllViews();
                renderEarlier(thread, thread.summaries, older);
                thread.fingerprint = fingerprint;
            }
            if (runs.length() > 0) openLatest(thread, runs.getJSONObject(0));
            if (follow) thread.toEnd();
        });
        page.removeView(watch.refresh);
        page.addView(watch.refresh, 0);
        reloadSession(watch, activeRun == null);
    }

    private void openLatest(Conversation thread, JSONObject run) throws Exception {
        String id = EdgeClient.id(run);
        thread.previous = run.optString("prompt");
        if (id.equals(activeRun)) return;
        if (!id.equals(thread.autoReadRun)) thread.autoReadRun = null;
        thread.latest.removeAllViews();
        thread.latest.setLayoutParams(new LinearLayout.LayoutParams(-1, -2));
        thread.latest.setGravity(Gravity.START | Gravity.TOP);
        mountRun(thread.latest, id);
        runPrompt.setText(thread.previous);
        runPrompt.setVisibility(thread.previous.isEmpty() ? View.GONE : View.VISIBLE);
        loadRun();
    }

    private void renderEarlier(Conversation thread, LinearLayout target, JSONArray runs) throws Exception {
        for (int i = runs.length() - 1; i >= 0; i--) {
            JSONObject run = runs.getJSONObject(i);
            String id = EdgeClient.id(run);
            promptBubble(target, run.optString("prompt"));
            String preview = run.optString("reply_preview");
            if (!preview.isEmpty()) {
                LinearLayout answerCards = new LinearLayout(this);
                answerCards.setOrientation(LinearLayout.VERTICAL);
                target.addView(answerCards, new LinearLayout.LayoutParams(-1, -2));
                renderTypelessReply(answerCards, id, preview, preview.length());
            }
            boolean showRunDetails = preview.isEmpty() || run.optBoolean("has_tools") || run.optBoolean("has_artifacts")
                || run.optInt("activity_count", 0) > 0;
            if (showRunDetails) {
                disclosure(target, MobileSheet.t("过程与附件", "Process & files"), details -> {
                if (details.getChildCount() != 0) return;
                text(details, "Loading details…", 15, NOTE, false);
                EdgeClient client = edge;
                fetch(() -> client.get("runs/" + id), full -> {
                    details.removeAllViews();
                    String body = full.optString("reply");
                    if (!body.isEmpty() && !body.equals(preview)) {
                        TextView answer = text(details, "", 16, INK, false);
                        answer.setTextIsSelectable(true);
                        answer.setLinkTextColor(ACTION);
                        renderReplyLinks(answer, id, body, body.length());
                    }
                    if (!body.trim().isEmpty()) replySpeechButton(details, () -> body);
                    addToolEvents(details, full, 0);
                    addDocumentAttachments(details, full);
                    addArtifacts(details, full);
                    quiet(details, MobileSheet.t("打开详情", "Open details"), () -> showRun(thread.task, id));
                }, null, details::isAttachedToWindow, error -> {
                    details.removeAllViews();
                    report(error);
                });
                });
            }
        }
    }

    private LinearLayout disclosure(LinearLayout parent, String title, Consumer<LinearLayout> onOpen) {
        Button label = quiet(parent, "›  " + title, () -> { });
        label.setContentDescription(title);
        return disclosure(parent, label, onOpen);
    }

    private LinearLayout disclosure(LinearLayout parent, Button label, Consumer<LinearLayout> onOpen) {
        LinearLayout.LayoutParams lp = (LinearLayout.LayoutParams) label.getLayoutParams();
        lp.width = -2;
        lp.topMargin = dp(4);
        lp.bottomMargin = dp(4);
        label.setLayoutParams(lp);
        label.setTextSize(13);
        label.setMinHeight(dp(30));
        label.setMinimumHeight(dp(30));
        label.setBackground(actionSurface(0, 0, 12));
        label.setTextColor(actionInk(NOTE));
        label.setPadding(dp(2), dp(4), dp(8), dp(4));
        LinearLayout content = threadSection(parent);
        content.setPadding(dp(12), dp(4), dp(12), dp(8));
        content.setVisibility(View.GONE);
        if (Build.VERSION.SDK_INT >= 30) label.setStateDescription("Collapsed");
        label.setOnClickListener(view -> {
            boolean open = content.getVisibility() == View.GONE;
            label.setText((open ? "⌄  " : "›  ") + label.getContentDescription());
            if (Build.VERSION.SDK_INT >= 30) label.setStateDescription(open ? "Expanded" : "Collapsed");
            content.setVisibility(open ? View.VISIBLE : View.GONE);
            if (!open) replySpeech.stopIfHidden();
            if (open && onOpen != null) onOpen.accept(content);
        });
        return content;
    }

    private final class ReadGroup {
        final int first;
        final Button label;
        final LinearLayout rows;
        View firstDetail;
        int count;

        ReadGroup(LinearLayout parent, int first) {
            this.first = first;
            label = quiet(parent, "", () -> { });
            rows = disclosure(parent, label, null);
            label.setVisibility(View.GONE);
            rows.setPadding(0, 0, 0, 0);
            rows.setVisibility(View.VISIBLE);
        }

        void add(JSONObject run, JSONObject entry, JSONObject tool) {
            View detail = addToolEvent(rows, run, entry, tool);
            count++;
            if (count == 1) {
                firstDetail = detail;
                return;
            }
            if (count == 2) {
                rows.setPadding(dp(12), 0, dp(12), dp(8));
                rows.setVisibility(firstDetail.getVisibility());
                if (Build.VERSION.SDK_INT >= 30 && rows.getVisibility() == View.VISIBLE) {
                    label.setStateDescription("Expanded");
                }
                label.setVisibility(View.VISIBLE);
            }
            String title = "Read " + count + " sources";
            label.setContentDescription(title);
            label.setText((rows.getVisibility() == View.VISIBLE ? "⌄  " : "›  ") + title);
        }
    }

    private void addToolEvents(LinearLayout target, JSONObject run, int start) {
        JSONArray activities = run.optJSONArray("activities");
        ReadGroup group = (ReadGroup) target.getTag();
        for (int i = start; activities != null && i < activities.length(); i++) {
            JSONObject entry = activities.optJSONObject(i);
            JSONObject kind = entry == null ? null : entry.optJSONObject("kind");
            JSONObject tool = kind == null ? null : kind.optJSONObject("Tool");
            if (tool == null) continue;
            int first = tool.optBoolean("ok") ? entry.optInt("read_group_start", -1) : -1;
            if (first >= 0 && first <= i) {
                if (group == null || group.first != first) group = new ReadGroup(target, first);
                group.add(run, entry, tool);
            } else {
                group = null;
                addToolEvent(target, run, entry, tool);
            }
        }
        target.setTag(group);
    }

    private LinearLayout addToolEvent(LinearLayout target, JSONObject run, JSONObject entry, JSONObject tool) {
        boolean ok = tool.optBoolean("ok");
        JSONObject preview = tool.optJSONObject("preview");
        return disclosure(target, tool.optString("title", "Tool") + (ok ? "" : " · Failed"), detail -> {
            if (detail.getChildCount() != 0) return;
            int attachment = entry.optInt("attachment_read", -1);
            if (preview != null) attachment = preview.optInt("Image", attachment);
            boolean hasPreview = ok && addToolAttachmentPreview(detail, run, attachment);
            JSONObject page = preview == null ? null : preview.optJSONObject("WebSnapshot");
            String excerpt = preview == null ? "" : preview.optString("Text", page == null ? "" : page.optString("text"));
            JSONArray artifacts = run.optJSONArray("artifacts");
            if (excerpt.isEmpty() && preview != null && artifacts != null) {
                JSONObject artifact = artifacts.optJSONObject(preview.optInt("Artifact", -1));
                if (artifact != null) excerpt = artifact.optString("name");
            }
            if (!excerpt.isEmpty() || !hasPreview) {
                TextView line = text(detail, excerpt.isEmpty() ? (ok ? "Tool finished" : "Tool failed") : excerpt, 15, NOTE, false);
                line.setTextIsSelectable(true);
            }
        });
    }

    private boolean addToolAttachmentPreview(LinearLayout target, JSONObject run, int index) {
        JSONArray files = run.optJSONArray("attachments");
        if (files == null || index < 0 || index >= files.length()) return false;
        String name = files.optString(index, "");
        if (name.isEmpty()) return false;
        int number = index + 1;
        String id;
        try {
            id = EdgeClient.id(run);
        } catch (JSONException ignored) {
            return false;
        }
        if (artifactNumbers(run.optJSONArray("image_attachments")).contains(number)) {
            EdgeClient client = edge;
            quiet(target, "Preview " + name, () -> openImage(name, client, () -> client.attachmentImage(id, number)));
            return true;
        }
        if (!FilensPreview.available()) return false;
        JSONArray documents = run.optJSONArray("document_attachments");
        for (int i = 0; documents != null && i < documents.length(); i++) {
            JSONObject document = documents.optJSONObject(i);
            if (document == null || document.optInt("number") != number) continue;
            String format = document.optString("format");
            if (EdgeClient.documentMime(format) == null) return false;
            String path = EdgeClient.sourcePath(id, "mocon-attachment:" + number + "/1") + "&file=true";
            quiet(target, "Preview " + name, () -> openFilensDocument(path, name, format, null));
            return true;
        }
        return false;
    }

    private void loadEarlier(Conversation thread) {
        if (thread.before == null || thread.paging || sessionWatch.busy) return;
        EdgeClient client = edge;
        SessionWatch watch = sessionWatch;
        String before = thread.before;
        thread.paging = true;
        watch.paged = true;
        thread.older.setEnabled(false);
        fetch(() -> client.get("tasks/" + thread.task + "?before=" + Uri.encode(before)), listing -> {
            int height = thread.earlier.getHeight() + thread.older.getHeight();
            int position = thread.scroll.getScrollY();
            LinearLayout batch = new LinearLayout(this);
            batch.setOrientation(LinearLayout.VERTICAL);
            renderEarlier(thread, batch, listing.getJSONArray("runs"));
            thread.earlier.addView(batch, 0);
            thread.before = listing.isNull("next_before") ? null : EdgeClient.id(listing, "next_before");
            thread.older.setVisibility(thread.before == null ? View.GONE : View.VISIBLE);
            thread.afterLayout(() -> thread.scroll.scrollTo(0, position + thread.earlier.getHeight()
                + (thread.older.isShown() ? thread.older.getHeight() : 0) - height));
        }, () -> {
            thread.paging = false;
            thread.older.setEnabled(true);
        }, () -> watch == sessionWatch && before.equals(thread.before));
    }

    private void updateTask(String id, String field, boolean value, View options) {
        EdgeClient client = edge;
        options.setEnabled(false);
        message("Updating task…");
        fetch(() -> client.editTask(id, field, value), saved -> reloadSession(sessionWatch, true),
            () -> options.setEnabled(true));
    }

    private void renameTask(String id, String title) {
        final Dialog[] sheetRef = new Dialog[1];
        sheetRef[0] = MobileSheet.show(this, theme,
            MobileSheet.t("重命名任务", "Rename task"), null, false, body -> {
                EditText name = new EditText(this);
                name.setHint(MobileSheet.t("输入任务名称", "Task name"));
                name.setHintTextColor(theme.muted);
                name.setTextColor(INK);
                name.setTextSize(15);
                name.setSingleLine();
                name.setText(title);
                name.selectAll();
                name.setBackground(actionSurface(theme.surfaceAlt, theme.border, 16));
                name.setPadding(dp(14), dp(12), dp(14), dp(12));
                LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
                lp.bottomMargin = dp(12);
                body.addView(name, lp);
                Button save = primary(body, MobileSheet.t("保存", "Save"), () -> { });
                save.setOnClickListener(view -> {
                    String text = name.getText().toString().trim();
                    if (text.isEmpty() || text.codePointCount(0, text.length()) > 96 || text.codePoints().anyMatch(Character::isISOControl)) {
                        name.setError(MobileSheet.t("请输入 1–96 个字符", "Enter 1–96 characters on one line."));
                        return;
                    }
                    EdgeClient client = edge;
                    save.setEnabled(false);
                    name.setEnabled(false);
                    save.setText(MobileSheet.t("保存中…", "Saving…"));
                    fetch(() -> client.editTask(id, "title", text), saved -> {
                        if (sheetRef[0] != null) sheetRef[0].dismiss();
                        String updated = saved.optString("title", text);
                        if (conversation != null && id.equals(conversation.task) && conversation.title != null) {
                            conversation.title.setText(updated);
                        }
                    }, () -> {
                        if (sheetRef[0] != null && sheetRef[0].isShowing()) {
                            save.setEnabled(true);
                            name.setEnabled(true);
                            save.setText(MobileSheet.t("保存", "Save"));
                        }
                    }, () -> sheetRef[0] != null && sheetRef[0].isShowing());
                });
                MobileSheet.showKeyboard(this, name);
            });
    }

    private static final class ComposeDraft {
        String availableConsultation;
        String consultation;
        final Map<String, String> files = new LinkedHashMap<>();
        final Map<String, String> documents = new LinkedHashMap<>();
        final List<String> branchAttachments = new ArrayList<>();
        PhoneDocument pendingDocument;
        boolean uploading;
        boolean recommending;
        int limit = 5;
        String workflow;
        int version;

        int attachmentCount() { return files.size() + documents.size() + branchAttachments.size() + (pendingDocument == null ? 0 : 1); }
    }

    private void leaveDocumentDraft() {
        if (composeDraft != null && composeDraft.pendingDocument != null) composeDraft.pendingDocument.cancel();
        composeDraft = null;
        documentPicked = null;
    }

    private void addComposer(Conversation thread) {
        boolean personal = edge.isPersonal();
        LinearLayout host = threadBottomDock != null ? threadBottomDock : (LinearLayout) thread.scroll.getParent();
        LinearLayout composer = threadSection(host);
        composer.setPadding(0, 0, 0, 0);
        ScrollView toolsScroll = new ScrollView(this) {
            @Override protected void onMeasure(int width, int height) {
                int limit = dp(Math.min(240, Math.max(72, getResources().getConfiguration().screenHeightDp / 3)));
                if (MeasureSpec.getMode(height) != MeasureSpec.UNSPECIFIED)
                    limit = Math.min(limit, MeasureSpec.getSize(height));
                super.onMeasure(width, MeasureSpec.makeMeasureSpec(limit, MeasureSpec.AT_MOST));
            }
        };
        toolsScroll.setBackground(theme.rounded(this, theme.surface, 20, theme.pillBorder));
        toolsScroll.setElevation(dp(8));
        toolsScroll.setClipToOutline(true);
        toolsScroll.setVisibility(View.GONE);
        LinearLayout.LayoutParams toolSize = new LinearLayout.LayoutParams(-1, -2);
        toolSize.bottomMargin = dp(8);
        composer.addView(toolsScroll, toolSize);
        LinearLayout tools = new LinearLayout(this);
        tools.setOrientation(LinearLayout.VERTICAL);
        tools.setPadding(dp(8), dp(6), dp(8), dp(6));
        toolsScroll.addView(tools);
        LinearLayout bar = new LinearLayout(this);
        bar.setGravity(Gravity.BOTTOM);
        bar.setPadding(dp(6), dp(5), dp(6), dp(5));
        bar.setBackground(theme.rounded(this, theme.pillBg, 28, theme.pillBorder));
        bar.setElevation(dp(6));
        composer.addView(bar, new LinearLayout.LayoutParams(-1, -2));
        EditText prompt = new EditText(this);
        prompt.setHint("Message Mocon…");
        prompt.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        prompt.setMaxLines(4);
        prompt.setMinHeight(dp(44));
        prompt.setTextSize(15);
        prompt.setTextColor(INK);
        prompt.setHintTextColor(theme.muted);
        prompt.setGravity(Gravity.CENTER_VERTICAL | Gravity.START);
        prompt.setBackground(null);
        prompt.setPadding(dp(4), dp(8), dp(6), dp(8));
        ImageButton toolsButton = iconButton(bar, "Tools and attachments", R.drawable.ic_add, false, () -> {
            boolean show = toolsScroll.getVisibility() != View.VISIBLE;
            boolean follow = thread.nearEnd();
            if (show) {
                getSystemService(InputMethodManager.class).hideSoftInputFromWindow(prompt.getWindowToken(), 0);
                prompt.clearFocus();
            }
            toolsScroll.setVisibility(show ? View.VISIBLE : View.GONE);
            if (follow) thread.toEnd();
        });
        toolsButton.setImageTintList(actionInk(NOTE));
        bar.addView(prompt, new LinearLayout.LayoutParams(0, -2, 1));
        prompt.setOnFocusChangeListener((view, focused) -> {
            if (focused) toolsScroll.setVisibility(View.GONE);
        });
        ComposeDraft draft = new ComposeDraft();
        composeDraft = draft;
        boolean restoring = pendingPrompt != null && Objects.equals(pendingTask, thread.task);
        if (restoring) {
            prompt.setText(pendingPrompt);
            draft.workflow = pendingWorkflow;
            draft.consultation = pendingConsultation;
            draft.files.putAll(pendingFiles);
            draft.documents.putAll(pendingDocuments);
            draft.branchAttachments.addAll(pendingBranchAttachments);
        }
        LinearLayout attachmentActions = threadSection(tools);
        Map<String, JSONObject> workflows = new LinkedHashMap<>();
        Button workflow = listAction(tools, workflowLabel(draft.workflow, workflows), () -> { });
        workflow.setCompoundDrawablesRelative(null, null, icon(R.drawable.ic_down, 16, NOTE), null);
        CheckBox consultation = new CheckBox(this);
        consultation.setTextColor(INK);
        consultation.setMinHeight(dp(48));
        consultation.setVisibility(View.GONE);
        tools.addView(consultation);
        TextView consultationDetails = text(tools, "The home node sends this question and verified excerpts to the model.", 14, NOTE, false);
        consultationDetails.setVisibility(View.GONE);
        Runnable showConsultation = () -> {
            String alias = draft.consultation != null ? draft.consultation : draft.availableConsultation;
            boolean visible = alias != null && draft.workflow != null && draft.workflow.startsWith("retrieval:");
            consultation.setVisibility(visible ? View.VISIBLE : View.GONE);
            consultationDetails.setVisibility(visible ? View.VISIBLE : View.GONE);
            if (visible) {
                consultation.setText("Use " + alias + " after retrieval");
                consultation.setChecked(draft.consultation != null);
            }
        };
        consultation.setOnClickListener(v -> {
            draft.consultation = consultation.isChecked() ? draft.availableConsultation : null;
            draft.version++;
            showConsultation.run();
        });
        workflow.setOnClickListener(v -> {
            List<String> ids = new ArrayList<>();
            List<String> research = new ArrayList<>();
            ids.add(null);
            for (Map.Entry<String, JSONObject> item : workflows.entrySet()) {
                (item.getValue().optBoolean("research") ? research : ids).add(item.getKey());
            }
            // The empty ID is a menu entry only. Installed workflows have nonempty IDs.
            if (!research.isEmpty()) ids.add(1, "");
            String[] labels = ids.stream().map(id -> "".equals(id) ? "Research" : workflowLabel(id, workflows))
                .toArray(String[]::new);
            Consumer<String> select = id -> {
                if (!Objects.equals(draft.workflow, id)) draft.consultation = null;
                draft.workflow = id;
                draft.version++;
                workflow.setText(workflowLabel(id, workflows));
                showConsultation.run();
            };
            int checked = ids.indexOf(research.contains(draft.workflow) ? "" : draft.workflow);
            new AlertDialog.Builder(this).setTitle("Choose a workflow")
                .setSingleChoiceItems(labels, checked, (dialog, index) -> {
                    dialog.dismiss();
                    String id = ids.get(index);
                    if ("".equals(id)) {
                        String[] choices = research.stream().map(item -> workflowLabel(item, workflows))
                            .toArray(String[]::new);
                        new AlertDialog.Builder(this).setTitle("Research")
                            .setSingleChoiceItems(choices, research.indexOf(draft.workflow), (submenu, choice) -> {
                                submenu.dismiss();
                                select.accept(research.get(choice));
                            }).setNegativeButton("Back", (submenu, button) -> workflow.performClick()).show();
                    } else {
                        select.accept(id);
                    }
                }).setNegativeButton("Close", null).show();
        });
        workflow.setVisibility(draft.workflow == null ? View.GONE : View.VISIBLE);
        Button suggest = listAction(tools, "Suggest a workflow", () -> { });
        suggest.setVisibility(View.GONE);
        suggest.setOnClickListener(v -> suggestWorkflow(thread.task, prompt.getText().toString().trim(), draft,
            workflows, workflow, suggest, null, null, showConsultation));
        Button suggestLocal = listAction(tools, "Suggest on this phone", () -> { });
        suggestLocal.setVisibility(View.GONE);
        LinearLayout attached = threadSection(attachmentActions);
        showAttachedFiles(attached, draft);
        if (!restoring) thread.branchDraft = seed -> {
            if (prompt.length() == 0) {
                prompt.setText(seed.optString("prompt"));
                if (!seed.isNull("workflow")) draft.workflow = seed.optString("workflow");
                workflow.setText(workflowLabel(draft.workflow, workflows));
                showConsultation.run();
            }
            JSONArray inherited = seed.optJSONArray("attachments");
            if (inherited != null) {
                for (int i = 0; i < inherited.length(); i++) draft.branchAttachments.add(inherited.optString(i));
            }
            showAttachedFiles(attached, draft);
        };
        Button selectDocument = listAction(attachmentActions, "Attach document", () -> { });
        selectDocument.setVisibility(View.GONE);
        if (!personal) listAction(attachmentActions, "Attach shared file", () -> chooseSharedFile(attached, draft));
        Button selectContact = listAction(tools, "Insert contact detail", () -> chooseContactField(draft, prompt));
        selectContact.setVisibility(View.GONE);
        ImageButton micButton = iconButton(bar, "Voice input", R.drawable.ic_mic, false, () -> { });
        micButton.setImageTintList(actionInk(NOTE));
        micButton.setOnClickListener(v -> toggleVoiceInput(prompt, micButton));
        ImageButton submit = iconButton(bar, "Send", R.drawable.ic_send, true, () -> { });
        syncComposerButton = () -> {
            boolean stopping = activeRunStreaming || submitting;
            if (stopping) {
                submit.setImageDrawable(icon(R.drawable.ic_speech_stop, 18, theme.actionInk));
                submit.setContentDescription(MobileSheet.t("停止生成", "Stop"));
                submit.setEnabled(activeRunStreaming && activeRun != null && !submitting);
            } else {
                submit.setImageDrawable(icon(R.drawable.ic_send, 19, theme.actionInk));
                submit.setContentDescription(MobileSheet.t("发送", "Send"));
                submit.setEnabled(!prompt.getText().toString().trim().isEmpty());
            }
        };
        syncComposerButton.run();
        prompt.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) { }
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) {
                draft.version++;
                if (syncComposerButton != null) syncComposerButton.run();
            }
            @Override public void afterTextChanged(Editable text) { }
        });
        submit.setOnClickListener(view -> {
            if (activeRunStreaming && activeRun != null) {
                activeRunStreaming = false;
                if (syncComposerButton != null) syncComposerButton.run();
                action("cancel", new JSONObject());
                return;
            }
            JSONObject selected = workflows.get(draft.workflow);
            if (selected != null && selected.optBoolean("image_generation") && draft.attachmentCount() > 0) {
                message("Remove attachments before generating an image from text.");
                return;
            }
            if (selected != null && selected.optBoolean("video_generation") && draft.attachmentCount() > 1) {
                message("Keep one PNG or JPEG as the first frame, or remove all attachments to generate from text.");
                return;
            }
            sendPrompt(thread, prompt.getText().toString().trim(), draft, () -> {
                prompt.setText("");
                draft.files.clear();
                draft.documents.clear();
                draft.branchAttachments.clear();
                draft.workflow = null;
                draft.consultation = null;
                workflow.setText(workflowLabel(null, workflows));
                showConsultation.run();
                showAttachedFiles(attached, draft);
                toolsScroll.setVisibility(View.GONE);
                prompt.clearFocus();
                getSystemService(InputMethodManager.class).hideSoftInputFromWindow(prompt.getWindowToken(), 0);
            }, busy -> {
                if (busy) {
                    toolsScroll.setVisibility(View.GONE);
                    getSystemService(InputMethodManager.class).hideSoftInputFromWindow(prompt.getWindowToken(), 0);
                }
                prompt.setEnabled(!busy);
                if (syncComposerButton != null) syncComposerButton.run();
                toolsButton.setEnabled(!busy);
            });
        });
        EdgeClient client = edge;
        fetch(() -> {
            try { return client.get("capabilities"); }
            catch (EdgeClient.Failure error) {
                if (error.status == 401) throw error;
                return new JSONObject();
            }
        }, capabilities -> {
            JSONArray available = capabilities.optJSONArray("workflows");
            JSONArray imageModels = capabilities.optJSONArray("image_models");
            JSONArray videoModels = capabilities.optJSONArray("video_models");
            JSONArray localMenu = new JSONArray();
            int recommendable = 0;
            for (int i = 0; available != null && i < available.length(); i++) {
                JSONObject item = available.getJSONObject(i);
                if (item.optBoolean("image_generation") && (imageModels == null || imageModels.length() == 0)) continue;
                if (item.optBoolean("video_generation") && (videoModels == null || videoModels.length() == 0)) continue;
                workflows.put(item.getString("id"), item);
                if (item.optBoolean("manual_only")) continue;
                recommendable++;
                if (item.has("kind")) localMenu.put(new JSONObject().put("id", item.getString("id"))
                    .put("title", item.getString("title")).put("description", item.getString("description"))
                    .put("kind", item.getString("kind")).put("commands", item.optJSONArray("commands")));
            }
            JSONArray retrieval = capabilities.optJSONArray("retrieval_sources");
            for (int i = 0; retrieval != null && i < retrieval.length(); i++) {
                JSONObject source = retrieval.getJSONObject(i);
                workflows.put(source.getString("id"), source);
            }
            workflow.setText(workflowLabel(draft.workflow, workflows));
            if (!workflows.isEmpty()) workflow.setVisibility(View.VISIBLE);
            Object alias = capabilities.opt("paired_retrieval_consultation");
            draft.availableConsultation = alias instanceof String ? (String) alias : null;
            showConsultation.run();
            if (capabilities.optBoolean("workflow_recommendation")) suggest.setVisibility(View.VISIBLE);
            if (localIntent.installed() && localMenu.length() > 0 && localMenu.length() == recommendable) {
                suggestLocal.setVisibility(View.VISIBLE);
                suggestLocal.setOnClickListener(v -> suggestWorkflow(thread.task, prompt.getText().toString().trim(),
                    draft, workflows, workflow, suggestLocal, localMenu, thread.previous, showConsultation));
            }
            draft.limit = capabilities.optInt("max_attachments", draft.limit);
            if (capabilities.optBoolean("contact_picker")) selectContact.setVisibility(View.VISIBLE);
            JSONArray formats = capabilities.optJSONArray("document_upload_formats");
            if (capabilities.optBoolean("paired_document_uploads") && formats != null && formats.length() > 0) {
                Set<String> supported = new HashSet<>();
                for (int i = 0; i < formats.length(); i++) supported.add(formats.getString(i));
                selectDocument.setVisibility(View.VISIBLE);
                selectDocument.setOnClickListener(v -> chooseDocument(attached, draft, supported));
            }
        }, null);
    }

    private static String workflowLabel(String id, Map<String, JSONObject> workflows) {
        if (id == null) return "General task";
        JSONObject item = workflows.get(id);
        if (item == null) return id;
        String title = item.optString("title", id);
        return item.optBoolean("search_by_keyword", true) ? title : title + " (URL only)";
    }

    private void suggestWorkflow(String task, String prompt, ComposeDraft draft,
                                 Map<String, JSONObject> workflows, Button workflow, Button suggest,
                                 JSONArray localMenu, String previous, Runnable showConsultation) {
        if (submitting || draft.recommending) return;
        boolean onPhone = localMenu != null;
        if (prompt.isEmpty() || !draft.files.isEmpty() || draft.pendingDocument != null) {
            message(prompt.isEmpty() ? "Enter a task first."
                : draft.pendingDocument != null ? "Finish uploading the document first."
                : "Choose a workflow manually when using shared files.");
            return;
        }
        if (onPhone && draft.attachmentCount() > 0) {
            message("For drafts with documents, choose a workflow or ask the home node.");
            return;
        }
        EdgeClient client = edge;
        int version = draft.version;
        int view = viewId;
        int lifecycle = lifecycleId;
        BooleanSupplier current = () -> view == viewId && draft.version == version && !submitting
            && (!onPhone || (foreground && lifecycle == lifecycleId));
        draft.recommending = true;
        suggest.setEnabled(false);
        suggest.setText(onPhone ? "Checking on this phone…" : "Checking with home node…");
        message("");
        List<String> documents = new ArrayList<>(draft.documents.keySet());
        fetch(() -> {
            if (!onPhone) return client.recommend(task, prompt, documents);
            if (!foreground || lifecycle != lifecycleId) return new JSONObject();
            return localIntent.recommend(prompt, previous, localMenu);
        }, result -> {
            JSONObject market = result.optJSONObject("market_suggestion");
            if (market != null) {
                new AlertDialog.Builder(this).setTitle(market.optString("title", "Suggested plugin"))
                    .setMessage(market.optString("description") + "\n\nInstall this plugin on your home node.")
                    .setPositiveButton("Close", null).show();
                return;
            }
            String state = result.optString("status");
            String suggested = result.optString("workflow", "");
            String id = ("workflow".equals(state) || "clarify".equals(state))
                && workflows.containsKey(suggested) ? suggested : null;
            String hint = result.optString("message");
            if (!"generic".equals(state) && id == null) {
                message(result.optString("message", "Choose a workflow manually or continue as a general task."));
                return;
            }
            new AlertDialog.Builder(this).setTitle("Suggested workflow")
                .setMessage(workflowLabel(id, workflows) + (hint.isEmpty() ? "" : "\n\n" + hint))
                .setPositiveButton("Use suggestion", (dialog, which) -> {
                    if (!current.getAsBoolean()) return;
                    if (!Objects.equals(draft.workflow, id)) draft.consultation = null;
                    draft.workflow = id;
                    draft.version++;
                    workflow.setText(workflowLabel(id, workflows));
                    if (!hint.isEmpty()) message(hint);
                    showConsultation.run();
                }).setNegativeButton("Close", null).show();
        }, () -> {
            draft.recommending = false;
            suggest.setEnabled(true);
            suggest.setText(onPhone ? "Suggest on this phone" : "Suggest a workflow");
        }, current);
    }

    private void showAttachedFiles(LinearLayout attached, ComposeDraft draft) {
        attached.removeAllViews();
        if (!draft.branchAttachments.isEmpty()) {
            text(attached, "Original attachments · " + String.join(", ", draft.branchAttachments), 14, NOTE, false);
            listAction(attached, "Remove original attachments", () -> {
                draft.branchAttachments.clear();
                draft.version++;
                showAttachedFiles(attached, draft);
            });
        }
        for (Map.Entry<String, String> file : draft.files.entrySet()) {
            String id = file.getKey();
            listAction(attached, "Remove " + file.getValue(), () -> {
                draft.files.remove(id);
                draft.version++;
                showAttachedFiles(attached, draft);
            });
        }
        for (Map.Entry<String, String> document : draft.documents.entrySet()) {
            String id = document.getKey();
            listAction(attached, "Remove " + document.getValue(), () -> {
                draft.documents.remove(id);
                draft.version++;
                removeDocument(id);
                showAttachedFiles(attached, draft);
            });
        }
        if (draft.pendingDocument != null) {
            if (!draft.uploading) listAction(attached, "Retry document upload", () -> uploadDocument(attached, draft));
            listAction(attached, draft.uploading ? "Cancel upload" : "Remove unfinished upload", () -> {
                String id = draft.pendingDocument.cancel();
                boolean wasUploading = draft.uploading;
                draft.pendingDocument = null;
                draft.uploading = false;
                draft.version++;
                if (!wasUploading) removeDocument(id);
                message("");
                showAttachedFiles(attached, draft);
            });
        }
    }

    private void chooseDocument(LinearLayout attached, ComposeDraft draft, Set<String> formats) {
        if (draft.pendingDocument != null) { message("Finish or remove the current upload first."); return; }
        if (draft.attachmentCount() >= draft.limit) { message("This task can use up to " + draft.limit + " attachments."); return; }
        documentPicked = uri -> {
            draft.pendingDocument = new PhoneDocument(uri, getCacheDir(), formats);
            draft.version++;
            uploadDocument(attached, draft);
        };
        Intent picker = new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*").addCategory(Intent.CATEGORY_OPENABLE);
        startActivityForResult(picker, SELECT_DOCUMENT);
    }

    private void chooseContactField(ComposeDraft draft, EditText prompt) {
        new AlertDialog.Builder(this).setTitle("Insert contact detail")
            .setItems(new String[]{"Phone number", "Email address"}, (dialog, index) -> {
                if (draft != composeDraft || contactFieldPicked != null) return;
                EdgeClient home = edge;
                boolean email = index == 1;
                String type = email ? ContactsContract.CommonDataKinds.Email.CONTENT_TYPE
                    : ContactsContract.CommonDataKinds.Phone.CONTENT_TYPE;
                contactFieldPicked = uri -> fetch(() -> readContactField(uri, email), value -> {
                    Editable text = prompt.getText();
                    if (text.length() > 0 && text.charAt(text.length() - 1) != '\n') text.append('\n');
                    text.append(email ? "Email: " : "Phone: ").append(value);
                    prompt.setSelection(text.length());
                }, null, () -> composeDraft == draft && edge == home);
                try {
                    startActivityForResult(new Intent(Intent.ACTION_PICK).setType(type), SELECT_CONTACT_FIELD);
                } catch (ActivityNotFoundException unavailable) {
                    contactFieldPicked = null;
                    message("This phone has no contact picker for that field.");
                }
            }).show();
    }

    private String readContactField(Uri uri, boolean email) throws IOException {
        String expected = email ? ContactsContract.CommonDataKinds.Email.CONTENT_ITEM_TYPE
            : ContactsContract.CommonDataKinds.Phone.CONTENT_ITEM_TYPE;
        String id = uri.getLastPathSegment();
        if (!"content".equals(uri.getScheme()) || !ContactsContract.AUTHORITY.equals(uri.getAuthority())
            || id == null || !id.matches("[0-9]+")) {
            throw new IOException("The contact picker did not return a contact field.");
        }
        try (Cursor row = getContentResolver().query(uri,
            new String[]{ContactsContract.Data.DATA1, ContactsContract.Data.MIMETYPE}, null, null, null)) {
            if (row == null || row.getCount() != 1 || !row.moveToFirst()
                || !expected.equals(row.getString(1)) || row.isNull(0)) {
                throw new IOException("The contact picker did not return the selected field.");
            }
            String value = row.getString(0).trim();
            if (value.isEmpty() || value.length() > 256 || value.codePoints().anyMatch(Character::isISOControl)) {
                throw new IOException("The chosen contact field could not be inserted.");
            }
            return value;
        } catch (IllegalArgumentException | SecurityException unavailable) {
            throw new IOException("Could not read the selected contact field.");
        }
    }

    private void uploadDocument(LinearLayout attached, ComposeDraft draft) {
        PhoneDocument document = draft.pendingDocument;
        if (document == null || draft.uploading) return;
        EdgeClient client = edge;
        int screen = viewId;
        BooleanSupplier current = () -> viewId == screen && draft.pendingDocument == document;
        draft.uploading = true;
        message("Opening the selected document…");
        showAttachedFiles(attached, draft);
        fetch(() -> document.send(getContentResolver(), client, progress -> main.post(() -> {
            if (current.getAsBoolean()) message(progress);
        })), result -> {
            String id = result.getString("upload_id");
            draft.documents.put(id, result.getString("name"));
            draft.pendingDocument = null;
            draft.uploading = false;
            draft.version++;
            message("");
            showAttachedFiles(attached, draft);
        }, null, current, error -> {
            draft.uploading = false;
            showAttachedFiles(attached, draft);
            report(error);
        });
    }

    private void removeDocument(String id) {
        if (id == null) return;
        EdgeClient client = edge;
        fetch(() -> { client.removeUpload(id); return null; }, result -> { }, null);
    }

    private void chooseSharedFile(LinearLayout attached, ComposeDraft draft) {
        Map<String, String> selected = draft.files;
        EdgeClient client = edge;
        fetch(() -> client.get("resources"), response -> {
            int limit = response.getInt("attachment_limit");
            if (draft.attachmentCount() >= limit) {
                message("This task can use up to " + limit + " attachments.");
                return;
            }
            JSONArray files = response.getJSONArray("files");
            List<JSONObject> available = new ArrayList<>();
            List<String> choices = new ArrayList<>();
            for (int index = 0; index < files.length(); index++) {
                JSONObject file = files.getJSONObject(index);
                if (selected.containsKey(file.getString("id"))) continue;
                choices.add(file.getString("name") + "\n" + file.getString("source"));
                available.add(file);
            }
            if (choices.isEmpty()) {
                message("No new shared files are available for this phone.");
                return;
            }
            message("");
            new AlertDialog.Builder(this).setTitle("Shared files")
                .setItems(choices.toArray(new String[0]), (dialog, index) -> {
                    if (draft.attachmentCount() >= limit) {
                        message("This task can use up to " + limit + " attachments.");
                        return;
                    }
                    JSONObject file = available.get(index);
                    selected.put(file.optString("id"), file.optString("name"));
                    draft.version++;
                    showAttachedFiles(attached, draft);
                }).setNegativeButton("Close", null).show();
        }, null);
    }

    private boolean submitting;

    private void clearPendingSubmission() {
        pendingPrompt = null;
        pendingTask = null;
        pendingWorkflow = null;
        pendingConsultation = null;
        pendingKey = null;
        pendingFiles.clear();
        pendingDocuments.clear();
        pendingBranchAttachments.clear();
    }

    private void sendPrompt(Conversation thread, String prompt, ComposeDraft draft, Runnable sent,
                            Consumer<Boolean> busy) {
        if (prompt.isEmpty()) {
            message("Enter a task first.");
            return;
        }
        if (submitting) return;
        if (draft.pendingDocument != null) { message("Finish or remove the document upload before submitting."); return; }
        String task = thread.task;
        List<String> ids = new ArrayList<>(draft.files.keySet());
        List<String> documents = new ArrayList<>(draft.documents.keySet());
        String workflow = draft.workflow;
        String consultation = workflow != null && workflow.startsWith("retrieval:") ? draft.consultation : null;
        if (!prompt.equals(pendingPrompt) || !Objects.equals(task, pendingTask)
            || !Objects.equals(workflow, pendingWorkflow)
            || !Objects.equals(consultation, pendingConsultation)
            || !documents.equals(new ArrayList<>(pendingDocuments.keySet()))
            || !draft.branchAttachments.equals(pendingBranchAttachments)
            || !ids.equals(new ArrayList<>(pendingFiles.keySet()))) {
            pendingKey = UUID.randomUUID().toString();
            pendingPrompt = prompt;
            pendingTask = task;
            pendingWorkflow = workflow;
            pendingConsultation = consultation;
            pendingFiles.clear();
            pendingFiles.putAll(draft.files);
            pendingDocuments.clear();
            pendingDocuments.putAll(draft.documents);
            pendingBranchAttachments.clear();
            pendingBranchAttachments.addAll(draft.branchAttachments);
        }
        EdgeClient client = edge;
        String key = pendingKey;
        boolean branchAttachments = !draft.branchAttachments.isEmpty();
        Object speechSession = autoReadReplies ? replySpeechSession : null;
        draft.version++;
        submitting = true;
        busy.accept(true);
        // Optimistic UI: clear composer & show user bubble + breathing dot immediately (Codex/Claude style)
        sent.run();
        if (thread.task == null) {
            thread.latest.removeAllViews();
            thread.latest.setGravity(Gravity.START | Gravity.TOP);
        }
        promptBubble(thread.latest, prompt);
        View pendingDot = createBreathingDot(thread.latest);
        setDotPulse(pendingDot, true);
        thread.toEnd();
        fetch(() -> {
            try {
                if (client.isPersonal()) local.awaitPersonalModel(client, () -> foreground && edge == client);
                return client.submit(task, prompt, workflow, consultation, ids, documents, branchAttachments, key);
            }
            finally { main.post(() -> submitting = false); }
        }, run -> {
            clearPendingSubmission();
            message("");
            thread.task = run.getString("task_id");
            thread.autoReadRun = speechSession != null && speechSession == replySpeechSession
                ? EdgeClient.id(run) : null;
            openLatest(thread, run);
            renderRun(run);
            thread.toEnd();
            watchConversation(thread);
        }, () -> busy.accept(false));
    }

    private void showRun(String task, String id) {
        showRun(id, "Back to session", () -> showTask(task));
    }

    private void showRun(String id, String backLabel, Runnable back) {
        screen("run", "Task run", backLabel, back);
        mountRun(page, id);
        loadRun();
    }

    private TextView promptBubble(LinearLayout container, String prompt) {
        TextView bubble = text(container, prompt, 15, theme.bubbleInk, false);
        GradientDrawable fill = theme.rounded(this, theme.bubbleBg, 20, BORDER);
        bubble.setBackground(fill);
        bubble.setPadding(dp(16), dp(11), dp(16), dp(11));
        bubble.setLineSpacing(dp(2), 1f);
        bubble.setMaxWidth(Math.max(dp(180), getResources().getDisplayMetrics().widthPixels - 2 * page.getPaddingLeft() - dp(40)));
        LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(-2, -2);
        size.gravity = Gravity.END;
        size.topMargin = dp(8);
        size.bottomMargin = dp(10);
        bubble.setLayoutParams(size);
        bubble.setTextIsSelectable(true);
        return bubble;
    }

    private View createBreathingDot(LinearLayout parent) {
        View dot = new View(this);
        dot.setBackground(theme.rounded(this, theme.accent, 6, 0));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(dp(10), dp(10));
        lp.topMargin = dp(6);
        lp.bottomMargin = dp(10);
        lp.setMarginStart(dp(4));
        parent.addView(dot, lp);
        return dot;
    }

    private void setDotPulse(View dot, boolean active) {
        if (thinkingPulse != null) {
            thinkingPulse.cancel();
            thinkingPulse = null;
        }
        if (dot == null) return;
        dot.setVisibility(active ? View.VISIBLE : View.GONE);
        if (active) {
            thinkingPulse = ObjectAnimator.ofFloat(dot, "alpha", 0.25f, 1.0f);
            thinkingPulse.setDuration(620);
            thinkingPulse.setRepeatMode(ValueAnimator.REVERSE);
            thinkingPulse.setRepeatCount(ValueAnimator.INFINITE);
            thinkingPulse.start();
        } else {
            dot.setAlpha(1.0f);
        }
    }

    private void mountRun(LinearLayout container, String id) {
        replySpeech.stop();
        activeRun = id;
        runPollIntervalMs = 300;
        readingRun = false;
        handingOff = false;
        executionChooser = null;
        controlsFingerprint = "";
        boolean inline = conversation != null;
        if (inline) runPrompt = promptBubble(container, "");
        LinearLayout execution = new LinearLayout(this);
        execution.setOrientation(LinearLayout.VERTICAL);
        if (!inline) {
            execution.setBackground(surface(WHITE, 16, BORDER));
            execution.setPadding(dp(16), dp(8), dp(16), dp(8));
        }
        LinearLayout.LayoutParams executionSize = new LinearLayout.LayoutParams(-1, -2);
        executionSize.bottomMargin = dp(inline ? 2 : 16);
        container.addView(execution, executionSize);
        thinkingDot = createBreathingDot(execution);
        setDotPulse(thinkingDot, true);
        runState = text(execution, "", inline ? 13 : 16, inline ? NOTE : INK, false);
        runState.setVisibility(View.GONE);
        runState.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        runError = text(execution, "", 15, INK, false);
        runError.setVisibility(View.GONE);
        runControls = new LinearLayout(this);
        runControls.setOrientation(LinearLayout.VERTICAL);
        execution.addView(runControls);
        if (!inline) runPrompt = text(container, "", 20, INK, true);
        runPrompt.setVisibility(View.GONE);
        runEvents = threadSection(container);
        shownActivities = 0;
        reply = text(container, "", 17, INK, false);
        reply.setVisibility(View.GONE);
        reply.setLineSpacing(dp(3), 1f);
        replyBody = null;
        reply.setTextIsSelectable(true);
        reply.setLinkTextColor(ACTION);
        replyCards = new LinearLayout(this);
        replyCards.setOrientation(LinearLayout.VERTICAL);
        replyCards.setVisibility(View.GONE);
        container.addView(replyCards, new LinearLayout.LayoutParams(-1, -2));
        runActions = new LinearLayout(this);
        runActions.setOrientation(LinearLayout.VERTICAL);
        container.addView(runActions);
        committedReply = "";
        replyFooter = new LinearLayout(this);
        replyFooter.setOrientation(LinearLayout.HORIZONTAL);
        replyFooter.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout.LayoutParams footerLp = new LinearLayout.LayoutParams(-1, -2);
        footerLp.topMargin = dp(4);
        footerLp.bottomMargin = dp(4);
        replyFooter.setVisibility(View.GONE);
        container.addView(replyFooter, footerLp);
        readReply = replySpeechButton(replyFooter, () -> committedReply);
        ImageButton copyReplyBtn = iconButton(replyFooter, MobileSheet.t("复制回复", "Copy reply"), R.drawable.ic_copy, false, () -> {
            String textToCopy = committedReply == null ? "" : committedReply.trim();
            if (textToCopy.isEmpty()) return;
            ClipboardManager clipboard = getSystemService(ClipboardManager.class);
            if (clipboard != null) {
                clipboard.setPrimaryClip(ClipData.newPlainText("Mocon", textToCopy));
                android.widget.Toast.makeText(this, MobileSheet.t("已复制", "Copied"), android.widget.Toast.LENGTH_SHORT).show();
            }
        });
        copyReplyBtn.setImageTintList(actionInk(NOTE));
        regenReplyBtn = iconButton(replyFooter, MobileSheet.t("重新生成", "Regenerate"), R.drawable.ic_regenerate, false, () -> { });
        regenReplyBtn.setImageTintList(actionInk(NOTE));
        regenReplyBtn.setVisibility(View.GONE);
    }

    private void loadRun() {
        if (activeRun == null || readingRun) return;
        main.removeCallbacks(refreshRun);
        readingRun = true;
        String id = activeRun;
        EdgeClient client = edge;
        fetch(() -> client.get("runs/" + id), this::renderRun, () -> {
            if (!id.equals(activeRun)) return;
            readingRun = false;
            if (foreground) main.postDelayed(refreshRun, runPollIntervalMs);
        }, () -> id.equals(activeRun));
    }

    private void renderRun(JSONObject run) throws Exception {
        if (!run.optString("id").equals(activeRun)) return;
        String state = run.getString("status");
        if ("running".equals(state)) {
            runPollIntervalMs = (edge != null && edge.isPersonal()) ? 180 : 350;
        } else if ("queued".equals(state)) {
            runPollIntervalMs = 500;
        } else {
            runPollIntervalMs = 2000;
        }
        JSONObject executor = run.optJSONObject("executor");
        String executorId = executor == null ? "" : executor.optString("device_id");
        String location = executorId.isEmpty() ? "" : edge.isPersonal() ? "this phone"
            : executorId.equals(edge.deviceId) ? "This phone" : executorId.equals("home") ? "Home node"
                : workerNames.getOrDefault(executorId, "a paired device");
        JSONObject capture = run.optJSONObject(run.has("recording_request") ? "recording_request" : "photo_request");
        boolean captureHere = capture != null && edge.deviceId.equals(capture.optString("target"));
        String capturePurpose = captureHere ? capture.optString("purpose").trim() : "";
        boolean generation = run.optBoolean("image_generation") || run.optBoolean("video_generation");
        boolean canResumeGeneration = run.optBoolean("image_resume") || run.optBoolean("video_resume");
        boolean canRetry = run.optBoolean("retry_available");
        boolean canRegenerate = run.optBoolean("regenerate_available");
        boolean canSelectReply = run.optBoolean("reply_select_available");
        boolean selectedReply = run.optBoolean("reply_selected");
        String step;
        switch (state) {
            case "queued":
                JSONObject wait = run.optJSONObject("queue_wait");
                step = "";
                if (wait != null && wait.optInt("position") > 0) {
                    switch (wait.optString("blocked")) {
                        case "paused": step = MobileSheet.t("队列已暂停", "Queue paused"); break;
                        case "model_unavailable": step = MobileSheet.t("等待模型就绪", "Waiting for model"); break;
                        case "pending_save": step = MobileSheet.t("等待保存", "Saving previous run"); break;
                    }
                    if (!step.isEmpty()) step += " · #" + wait.optInt("position");
                }
                break;
            case "running":
            case "complete":
                step = "";
                break;
            case "waiting_input": step = MobileSheet.t("等待确认", "Waiting for input"); break;
            case "failed": step = MobileSheet.t("未能完成任务", "Couldn't finish"); break;
            default: step = MobileSheet.t("已暂停", "Paused");
        }
        if (generation && "running".equals(state) && !run.isNull("pending_step")) {
            step = run.optString("pending_step", step);
        }
        String statusLabel = capture == null ? step : isRecording(capture) ? "Recording requested" : "Photo requested";
        if (capture != null && !captureHere) statusLabel = statusLabel + " on another device";
        if (!statusLabel.contentEquals(runState.getText())) runState.setText(statusLabel);
        runState.setVisibility(statusLabel.isEmpty() ? View.GONE : View.VISIBLE);
        String prompt = run.optString("prompt");
        if (!prompt.contentEquals(runPrompt.getText())) runPrompt.setText(prompt);
        runPrompt.setVisibility(prompt.isEmpty() || prompt.trim().equals(capturePurpose) ? View.GONE : View.VISIBLE);
        boolean streaming = "running".equals(state) || "queued".equals(state);
        activeRunStreaming = streaming;
        if (syncComposerButton != null) syncComposerButton.run();
        String content = run.optString("reply");
        committedReply = content;
        String draft = run.optString("draft");
        String body = content.isEmpty() ? draft : (draft.isEmpty() ? content : content + "\n" + draft);
        setDotPulse(thinkingDot, streaming && body.isEmpty() && statusLabel.isEmpty());
        boolean showFooter = !streaming && !content.trim().isEmpty();
        if (replyFooter != null) replyFooter.setVisibility(showFooter ? View.VISIBLE : View.GONE);
        readReply.setVisibility(showFooter ? View.VISIBLE : View.GONE);
        if (regenReplyBtn != null) {
            if (showFooter && (canRegenerate || canRetry)) {
                String op = canRegenerate ? "regenerate" : "retry";
                regenReplyBtn.setVisibility(View.VISIBLE);
                regenReplyBtn.setOnClickListener(view -> replaceRun(regenReplyBtn, op));
            } else {
                regenReplyBtn.setVisibility(View.GONE);
            }
        }
        replySpeech.stopIfHidden();
        JSONArray activities = run.optJSONArray("activities");
        int activityCount = activities == null ? 0 : activities.length();
        if (activityCount < shownActivities) {
            runEvents.removeAllViews();
            runEvents.setTag(null);
            shownActivities = 0;
        }
        addToolEvents(runEvents, run, shownActivities);
        shownActivities = activityCount;
        if (!body.equals(replyBody) || committedLength != content.length() || (!streaming && !body.equals(revealedReplyBody))) {
            replyBody = body;
            committedLength = content.length();
            updateStreamingReply(activeRun, body, committedLength, streaming);
        }
        if (replyCards != null) replyCards.setVisibility(body.isEmpty() ? View.GONE : View.VISIBLE);
        reply.setVisibility(View.GONE);
        String error = run.isNull("error") ? "" : run.optString("error");
        if (!error.contentEquals(runError.getText())) runError.setText(error);
        runError.setVisibility(error.isEmpty() ? View.GONE : View.VISIBLE);
        JSONObject question = run.optJSONObject("question");
        boolean complete = "complete".equals(state) && !run.optBoolean("persistence_pending");
        if (conversation != null && activeRun.equals(conversation.autoReadRun)) {
            if (complete) {
                conversation.autoReadRun = null;
                if (autoReadReplies && replySpeechSession != null) {
                    replySpeech.playWhenIdle(readReply, spokenReply(content));
                }
            } else if (!"complete".equals(state) && !"queued".equals(state)
                && !"running".equals(state) && !"waiting_input".equals(state)) {
                conversation.autoReadRun = null;
            }
        }
        boolean canSaveKnowledge = complete && run.optBoolean("knowledge_available");
        boolean canRemember = complete && run.optBoolean("memory_available");
        boolean canDiagnose = conversation == null && run.optBoolean("diagnostics_available");
        boolean canWorkflowHistory = conversation == null && run.optBoolean("workflow_run_history")
            && !run.optString("workflow").isEmpty();
        JSONArray imageAttachments = run.optJSONArray("image_attachments");
        JSONArray attachmentNames = run.optJSONArray("attachments");
        JSONArray documentAttachments = run.optJSONArray("document_attachments");
        JSONArray artifacts = run.optJSONArray("artifacts");
        JSONObject table = interactiveTable(artifacts);
        String identity = state + "/" + executorId + "/" + run.optString("execution_id") + "/"
            + (question == null ? "" : question.optString("id"))
            + "/" + (capture == null ? "" : capture.optString("id")) + "/" + generation + "/" + canResumeGeneration + "/" + complete + "/" + canSaveKnowledge + "/" + canRemember + "/" + imageAttachments
            + "/" + canRetry + "/" + canDiagnose + "/" + canWorkflowHistory + "/" + canRegenerate + "/" + canSelectReply + "/" + selectedReply
            + "/" + documentAttachments
            + "/" + (artifacts == null ? 0 : artifacts.length()) + "/" + run.optJSONArray("approved_artifacts")
            + "/" + (table == null ? "" : table.optString("title"));
        if (controlsFingerprint.equals(identity)) return;
        controlsFingerprint = identity;
        executionChooser = null;
        runControls.removeAllViews();
        runActions.removeAllViews();
        if (imageAttachments != null && attachmentNames != null) {
            String runId = run.getString("id");
            EdgeClient client = edge;
            for (int i = 0; i < imageAttachments.length(); i++) {
                int number = imageAttachments.getInt(i);
                String name = attachmentNames.optString(number - 1, "");
                if (!name.isEmpty()) button(runActions, "Preview " + name,
                    () -> openImage(name, client, () -> client.attachmentImage(runId, number)));
            }
        }
        addDocumentAttachments(runActions, run);
        if (canDiagnose) {
            String id = EdgeClient.id(run);
            Button diagnostics = quiet(runActions, "Run diagnostics", () -> { });
            diagnostics.setOnClickListener(view -> showRunDiagnostics(id, diagnostics, false, 0));
        }
        if (canWorkflowHistory) {
            String workflow = run.getString("workflow");
            String id = EdgeClient.id(run);
            button(runActions, "Workflow run history", () -> showWorkflowRuns(
                workflow, workflow, null, false, () -> showRun(id, "Back to run", pageBack)));
        }
        if (capture != null) {
            if (captureHere) {
                if (!capturePurpose.isEmpty()) text(runControls, capturePurpose, 16, INK, false);
                boolean recording = isRecording(capture);
                String id = EdgeClient.id(capture);
                boolean saved = id.matches("[a-f0-9]{32}") && captureFile(id, recording).isFile();
                text(runControls, recording ? "Listen before you send the recording." : "Review the photo before you send it.",
                    15, NOTE, false);
                String label = saved ? (recording ? "Retry sending recording" : "Retry sending photo")
                    : recording ? "Open recorder" : "Open camera";
                primary(runControls, label, () -> openCaptureRequest(capture, true));
                quiet(runControls, "Request options", () -> openCaptureRequest(capture));
            }
            addArtifacts(runActions, run);
            return;
        }
        if ("running".equals(state) || "interrupted".equals(state) || "stopped".equals(state) || "failed".equals(state)) {
            if (generation) {
                if (canResumeGeneration) primary(runControls, MobileSheet.t("在电脑端继续", "Continue on home node"), () -> action("resume", new JSONObject()));
            } else if (edge.isPersonal()) {
                if (!"running".equals(state)) primary(runControls, MobileSheet.t("在手机本地继续", "Continue on this phone"), () -> action("resume", new JSONObject()));
            } else if (!"running".equals(state)) {
                Button choose = primary(runControls, MobileSheet.t("选择执行设备", "Choose execution device"), () -> { });
                executionChooser = choose;
                choose.setEnabled(!handingOff);
                choose.setOnClickListener(view -> chooseExecutor(run, choose));
            }
        }
        if (canRetry && content.trim().isEmpty()) {
            Button retry = quiet(runActions, generation ? MobileSheet.t("重新生成", "Generate again") : MobileSheet.t("重新运行", "Run again"), () -> { });
            retry.setOnClickListener(view -> replaceRun(retry, "retry"));
        }
        if (canSelectReply) {
            quiet(runActions, MobileSheet.t("采纳此回答", "Use this answer"), () -> action("select_reply", new JSONObject()));
        }
        if (run.optBoolean("branch_available")) {
            String id = EdgeClient.id(run);
            Button edit = quiet(runActions, MobileSheet.t("编辑为新任务", "Edit as new task"), () -> { });
            edit.setOnClickListener(view -> {
                if (!Objects.equals(branchRun, id)) {
                    branchRun = id;
                    branchKey = UUID.randomUUID().toString();
                }
                String key = branchKey;
                EdgeClient client = edge;
                edit.setEnabled(false);
                fetch(() -> client.post("runs/" + id + "/branch", new JSONObject(), key), result -> {
                    branchRun = null;
                    branchKey = null;
                    showTask(EdgeClient.id(result, "task_id"));
                }, () -> edit.setEnabled(true));
            });
        }
        Set<Integer> draftArtifacts = artifactNumbers(question == null ? null : question.optJSONArray("review_artifacts"));
        if ("waiting_input".equals(state) && question != null) {
            text(runActions, question.optString("text", "Input requested"), 17, INK, true);
            primary(runActions, draftArtifacts.isEmpty() ? "Answer" : "Review result", () -> answer(question));
            button(runActions, "Cancel request", () -> action("cancel", new JSONObject()));
        }
        addArtifacts(runActions, run);
        if (canSaveKnowledge) {
            String id = EdgeClient.id(run);
            Runnable session = pageBack;
            Button save = button(runActions, "Save to knowledge", () -> { });
            save.setOnClickListener(v -> {
                EdgeClient client = edge;
                save.setEnabled(false);
                message("Saving knowledge page…");
                fetch(() -> client.put("runs/" + id + "/knowledge", null),
                    result -> showKnowledgePage(result, () -> showRun(id, "Back", session)),
                    () -> save.setEnabled(true));
            });
        }
        if (canRemember) {
            String id = EdgeClient.id(run);
            Runnable session = pageBack;
            button(runActions, "Save to workflow memory", () -> chooseMemoryLine(id, content, 0, 1, null,
                () -> showRun(id, "Back to session", session)));
        }
    }

    private void showRunDiagnostics(String id, Button control, boolean failuresOnly, int before) {
        EdgeClient client = edge;
        control.setEnabled(false);
        message("Loading run diagnostics…");
        String path = "runs/" + id + "/diagnostics?failures_only=" + failuresOnly
            + (before == 0 ? "" : "&before=" + before);
        fetch(() -> client.get(path), report -> {
            JSONObject counts = report.getJSONObject("counts");
            StringBuilder detail = new StringBuilder()
                .append("Model requests: ").append(counts.getInt("model_attempts"))
                .append("\nNo HTTP response: ").append(counts.getInt("model_without_http"))
                .append("\nNon-success HTTP status: ").append(counts.getInt("model_http_errors"))
                .append("\nTool events: ").append(counts.getInt("tool_events"))
                .append("\nTool failures: ").append(counts.getInt("tool_errors"));
            JSONObject checkpoint = report.optJSONObject("checkpoint");
            long tokens = checkpoint == null ? -1 : checkpoint.optLong("reported_tokens", -1);
            if (tokens >= 0) {
                detail.append("\nReported tokens: ").append(tokens);
            }
            appendHomeRouteDiagnostics(detail, report.optJSONObject("home_route"));
            int omitted = report.getInt("omitted_steps");
            int next = report.optInt("next_before", 0);
            if (omitted > 0) detail.append(next > 0 ? "\n\nEarlier steps: " : "\n\nEarlier steps omitted: ").append(omitted);
            JSONArray steps = report.getJSONArray("steps");
            if (steps.length() == 0) {
                detail.append(failuresOnly ? "\n\nNo failed steps." : "\n\nNo recorded steps on this page.");
            }
            for (int index = 0; index < steps.length(); index++) {
                JSONObject step = steps.getJSONObject(index);
                detail.append("\n\n").append(step.getInt("number")).append(". ");
                if ("model_route".equals(step.getString("kind"))) {
                    detail.append(step.getString("provider")).append(" · ").append(step.getString("model"))
                        .append("\n")
                        .append(step.isNull("http_status") ? "No HTTP response" : "HTTP " + step.getInt("http_status"))
                        .append(" · ").append(step.getLong("latency_ms")).append(" ms");
                    String failure = step.optString("failure", "");
                    if (!failure.isEmpty()) detail.append(" · ").append(failure.replace('_', ' '));
                } else {
                    detail.append(step.getString("title")).append(step.getBoolean("ok") ? " · Completed" : " · Failed");
                }
            }
            message("");
            AlertDialog.Builder dialog = new AlertDialog.Builder(this).setTitle("Run diagnostics")
                .setMessage(detail).setPositiveButton("Close", null);
            if (report.has("failures_only")) {
                dialog.setNeutralButton(failuresOnly ? "All steps" : "Failures only",
                    (shown, which) -> showRunDiagnostics(id, control, !failuresOnly, 0));
            }
            if (next > 0 || before > 0) {
                dialog.setNegativeButton(next > 0 ? "Earlier steps" : "Latest steps",
                    (shown, which) -> showRunDiagnostics(id, control, failuresOnly, next));
            }
            dialog.show();
        }, () -> control.setEnabled(true), () -> edge == client && id.equals(activeRun));
    }

    private static void appendHomeRouteDiagnostics(StringBuilder detail, JSONObject route) {
        if (route == null) return;
        JSONArray issues = route.optJSONArray("issues");
        JSONArray locations = route.optJSONArray("locations");
        detail.append("\n\nHome node route · ").append(route.optString("alias"));
        for (int index = 0; locations != null && index < locations.length(); index++) {
            String location = locations.optString(index);
            if (!"local".equals(location) && !"cloud".equals(location)) continue;
            detail.append("\n").append(index == 0 ? "Primary" : "Upstream " + (index + 1))
                .append(" · ").append("local".equals(location) ? "Local inference" : "Cloud inference");
        }
        for (int index = 0; issues != null && index < issues.length(); index++) {
            JSONObject issue = issues.optJSONObject(index);
            if (issue == null) continue;
            int position = issue.optInt("position");
            detail.append("\n").append(position == 1 ? "Primary" : "Upstream " + position);
            if (issue.optBoolean("paused")) detail.append(" · Paused for maintenance");
            if (issue.optBoolean("credentials_unavailable")) detail.append(" · Credentials unavailable");
            long backoff = issue.optLong("backoff_ms", 0);
            if (backoff > 0) detail.append(" · Backoff ≈ ").append(secondsRemaining(backoff)).append(" s");
            JSONObject circuit = issue.optJSONObject("circuit_breaker");
            if (circuit == null) continue;
            if ("open".equals(circuit.optString("state"))) {
                detail.append(" · Circuit open ≈ ").append(secondsRemaining(circuit.optLong("retry_after_ms", 0))).append(" s");
            } else if ("half_open".equals(circuit.optString("state"))) {
                detail.append(circuit.optBoolean("probing") ? " · Recovery probe in progress" : " · Waiting for a recovery probe");
            }
        }
    }

    private static long secondsRemaining(long milliseconds) {
        return 1 + (Math.max(1, milliseconds) - 1) / 1000;
    }

    private void addDocumentAttachments(LinearLayout target, JSONObject run) throws Exception {
        if (!FilensPreview.available()) return;
        JSONArray documents = run.optJSONArray("document_attachments");
        JSONArray names = run.optJSONArray("attachments");
        String id = EdgeClient.id(run);
        for (int index = 0; documents != null && names != null && index < documents.length(); index++) {
            JSONObject attachment = documents.getJSONObject(index);
            int number = attachment.optInt("number");
            String format = attachment.optString("format");
            String name = names.optString(number - 1);
            if (name.isEmpty() || EdgeClient.documentMime(format) == null) continue;
            String path = EdgeClient.sourcePath(id, "mocon-attachment:" + number + "/1") + "&file=true";
            button(target, "Preview " + name, () -> openFilensDocument(path, name, format, null));
        }
    }

    private void addArtifacts(LinearLayout target, JSONObject run) throws Exception {
        String id = EdgeClient.id(run);
        JSONArray artifacts = run.optJSONArray("artifacts");
        JSONObject question = run.optJSONObject("question");
        Set<Integer> draftArtifacts = artifactNumbers(question == null ? null : question.optJSONArray("review_artifacts"));
        Set<Integer> approvedArtifacts = artifactNumbers(run.optJSONArray("approved_artifacts"));
        boolean complete = "complete".equals(run.optString("status")) && !run.optBoolean("persistence_pending");
        for (int i = 0; artifacts != null && i < artifacts.length(); i++) {
            JSONObject artifact = artifacts.getJSONObject(i);
            JSONObject table = artifact.optJSONObject("table");
            if (table != null) {
                target.addView(MobileTheme.buildTableCard(this, theme, table,
                    () -> showInteractiveTable(table),
                    () -> message("Table copied")));
                continue;
            }
            JSONObject image = artifact.optJSONObject("image");
            JSONObject video = artifact.optJSONObject("video");
            String name = artifact.getString("name");
            int number = i + 1;
            String format = artifact.optString("document");
            boolean code = name.endsWith(".patch") || name.startsWith("patch-test-") && name.endsWith(".txt")
                || name.startsWith("patch-writeback-") && name.endsWith(".json");
            boolean textDraft = run.optBoolean("artifact_review") && format.isEmpty();
            boolean plainText = format.isEmpty() && image == null && video == null;
            if (complete && !edge.isPersonal() && artifact.optBoolean("shared_project")) {
                Button open = button(target, "Open project · " + name, () -> { });
                open.setOnClickListener(view -> openProject(id, number, name, open));
            } else if ((code || textDraft || plainText && (complete || edge.isPersonal()))
                    && !artifact.optString("content").isEmpty()) {
                String badge = draftArtifacts.contains(number) ? MobileSheet.t("待审", "Review")
                    : approvedArtifacts.contains(number) ? MobileSheet.t("已通过", "Approved")
                    : MobileSheet.t("文件", "File");
                String artifactText = artifact.optString("content");
                String trimmedArt = artifactText.trim();
                List<TypelessParser.TypelessBlock> parsedArt = TypelessParser.parseTypelessBlocks(trimmedArt);
                boolean hasTypelessBlock = false;
                for (TypelessParser.TypelessBlock blk : parsedArt) {
                    if (blk.kind != TypelessParser.BlockKind.TEXT) {
                        hasTypelessBlock = true;
                        break;
                    }
                }
                if (hasTypelessBlock) {
                    LinearLayout artHost = new LinearLayout(this);
                    artHost.setOrientation(LinearLayout.VERTICAL);
                    target.addView(artHost, new LinearLayout.LayoutParams(-1, -2));
                    MobileTheme.renderTypelessContent(this, theme, artHost, trimmedArt, (tv, segment, segStart) ->
                        renderReplyLinks(tv, id, segment, segment.length()),
                        () -> android.widget.Toast.makeText(this, (CharSequence) MobileSheet.t("已复制", "Copied"), android.widget.Toast.LENGTH_SHORT).show());
                } else if (code || name.endsWith("_code") || name.endsWith(".py") || name.endsWith(".js")
                        || name.endsWith(".ts") || name.endsWith(".java") || name.endsWith(".rs")
                        || name.endsWith(".sh") || name.endsWith(".sql")) {
                    String lang = name.contains(".") ? name.substring(name.lastIndexOf('.') + 1) : name;
                    target.addView(MobileTheme.buildCodeCard(this, theme, lang, trimmedArt,
                        () -> android.widget.Toast.makeText(this, (CharSequence) MobileSheet.t("已复制", "Copied"), android.widget.Toast.LENGTH_SHORT).show()));
                } else {
                    LinearLayout fileCard = new LinearLayout(this);
                    fileCard.setOrientation(LinearLayout.VERTICAL);
                    fileCard.setBackground(theme.rounded(this, theme.surface, 14, BORDER));
                    fileCard.setPadding(dp(14), dp(10), dp(14), dp(10));
                    LinearLayout.LayoutParams cardLp = new LinearLayout.LayoutParams(-1, -2);
                    cardLp.topMargin = dp(6);
                    cardLp.bottomMargin = dp(6);
                    target.addView(fileCard, cardLp);

                    LinearLayout head = new LinearLayout(this);
                    head.setOrientation(LinearLayout.HORIZONTAL);
                    head.setGravity(Gravity.CENTER_VERTICAL);
                    fileCard.addView(head, new LinearLayout.LayoutParams(-1, -2));

                    TextView titleView = new TextView(this);
                    titleView.setText(name);
                    titleView.setTextSize(14);
                    titleView.setTextColor(INK);
                    titleView.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
                    titleView.setSingleLine(true);
                    titleView.setEllipsize(android.text.TextUtils.TruncateAt.END);
                    head.addView(titleView, new LinearLayout.LayoutParams(0, -2, 1));

                    TextView badgeView = new TextView(this);
                    badgeView.setText(badge);
                    badgeView.setTextSize(11);
                    badgeView.setTextColor(NOTE);
                    badgeView.setBackground(theme.rounded(this, theme.surfaceAlt, 8, 0));
                    badgeView.setPadding(dp(7), dp(2), dp(7), dp(2));
                    LinearLayout.LayoutParams badgeLp = new LinearLayout.LayoutParams(-2, -2);
                    badgeLp.setMarginStart(dp(8));
                    head.addView(badgeView, badgeLp);

                    TextView excerpt = text(fileCard, trimmedArt, 14, NOTE, false);
                    excerpt.setPadding(0, dp(6), 0, dp(4));
                    excerpt.setMaxLines(4);
                    excerpt.setEllipsize(android.text.TextUtils.TruncateAt.END);

                    fileCard.setOnClickListener(v -> MobileSheet.show(this, theme, name, badge, false, body -> {
                        TextView full = text(body, artifactText, 14, INK, false);
                        full.setTextIsSelectable(true);
                        button(body, MobileSheet.t("复制内容", "Copy content"), () -> {
                            ClipboardManager cm = getSystemService(ClipboardManager.class);
                            if (cm != null) {
                                cm.setPrimaryClip(ClipData.newPlainText(name, artifactText));
                                android.widget.Toast.makeText(this, (CharSequence) MobileSheet.t("已复制", "Copied"), android.widget.Toast.LENGTH_SHORT).show();
                            }
                        });
                    }));
                }
            } else if (image != null && complete) {
                EdgeClient client = edge;
                button(target, "Preview " + name,
                    () -> openImage(name, client, () -> client.preview(id, number, image.optInt("length"))));
            } else if (video != null && EdgeClient.VIDEO_MIME.equals(video.optString("mime")) && complete) {
                button(target, "Play " + name, () -> openVideo(id, name, number));
            } else if (EdgeClient.documentMime(format) != null) {
                button(target, "Preview " + name, () -> openDocumentArtifact(id, name, format, number));
            }
        }
    }

    private void openProject(String run, int number, String name, Button open) {
        EdgeClient client = edge;
        int view = viewId;
        open.setEnabled(false);
        net.execute(() -> {
            try {
                String address = client.openProject(run, number);
                main.post(() -> {
                    if (view != viewId || edge != client || isDestroyed()) {
                        client.closeProject(address);
                        return;
                    }
                    open.setEnabled(true);
                    showProject(client, address, name);
                });
            } catch (Exception error) {
                main.post(() -> {
                    if (view != viewId || edge != client || isDestroyed()) return;
                    open.setEnabled(true);
                    report(error);
                });
            }
        });
    }

    private void showProject(EdgeClient client, String address, String name) {
        if (projectDialog != null) projectDialog.dismiss();
        Uri origin = Uri.parse(address);
        Dialog dialog = new Dialog(this);
        projectDialog = dialog;
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        button(content, "Close project", dialog::dismiss);
        WebView browser = new WebView(this);
        browser.setContentDescription(name);
        browser.getSettings().setJavaScriptEnabled(true);
        browser.getSettings().setAllowFileAccess(false);
        browser.getSettings().setAllowContentAccess(false);
        browser.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                Uri url = request.getUrl();
                return !"http".equals(url.getScheme()) || !origin.getAuthority().equals(url.getAuthority());
            }
        });
        content.addView(browser, new LinearLayout.LayoutParams(-1, 0, 1));
        dialog.setContentView(content);
        dialog.setOnDismissListener(unused -> {
            if (projectDialog == dialog) projectDialog = null;
            content.removeView(browser);
            browser.destroy();
            client.closeProject(address);
        });
        dialog.show();
        dialog.getWindow().setLayout(-1, -1);
        browser.loadUrl(address);
    }

    private static JSONObject interactiveTable(JSONArray artifacts) {
        for (int i = 0; artifacts != null && i < artifacts.length(); i++) {
            JSONObject artifact = artifacts.optJSONObject(i);
            if (artifact != null && artifact.optJSONObject("table") != null) return artifact.optJSONObject("table");
        }
        return null;
    }

    private void showInteractiveTable(JSONObject table) {
        JSONArray columns = table.optJSONArray("columns");
        JSONArray rows = table.optJSONArray("rows");
        if (columns == null || rows == null || columns.length() == 0) {
            message("Could not read this table.");
            return;
        }
        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setPadding(dp(20), dp(8), dp(20), dp(5));
        EditText filter = new EditText(this);
        filter.setSingleLine();
        filter.setHint("Filter cells");
        panel.addView(filter);
        ScrollView scroll = new ScrollView(this);
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(content);
        panel.addView(scroll, new LinearLayout.LayoutParams(-1, dp(292)));
        LinearLayout controls = new LinearLayout(this);
        controls.setGravity(Gravity.CENTER_VERTICAL);
        panel.addView(controls);
        int pageSize = 20;
        int[] page = {0};
        TextView count = text(panel, "", 14, NOTE, false);
        Button previous = button(controls, "Previous", () -> { });
        Button next = button(controls, "Next", () -> { });
        Runnable render = () -> {
            String needle = filter.getText().toString().trim().toLowerCase(Locale.ROOT);
            List<JSONArray> visible = new ArrayList<>();
            for (int index = 0; index < rows.length(); index++) {
                JSONArray row = rows.optJSONArray(index);
                if (row == null || row.length() != columns.length()) continue;
                boolean match = needle.isEmpty();
                for (int column = 0; !match && column < row.length(); column++) {
                    match = tableCellText(row, column).toLowerCase(Locale.ROOT).contains(needle);
                }
                if (match) visible.add(row);
            }
            content.removeAllViews();
            int start = page[0] * pageSize;
            for (int index = start; index < Math.min(start + pageSize, visible.size()); index++) {
                StringBuilder line = new StringBuilder();
                JSONArray row = visible.get(index);
                for (int column = 0; column < columns.length(); column++) {
                    if (column > 0) line.append('\n');
                    String value = tableCellText(row, column);
                    line.append(columns.optString(column)).append(" · ").append(value.isEmpty() ? "—" : value);
                }
                TextView entry = text(content, line.toString(), 16, INK, true);
                entry.setTextIsSelectable(true);
            }
            if (visible.isEmpty()) text(content, "No matching rows.", 16, NOTE, false);
            controls.setVisibility(visible.size() > pageSize ? View.VISIBLE : View.GONE);
            previous.setEnabled(page[0] > 0);
            next.setEnabled(start + pageSize < visible.size());
            count.setText(visible.size() + " / " + rows.length() + " rows");
            scroll.scrollTo(0, 0);
        };
        previous.setOnClickListener(v -> { page[0]--; render.run(); });
        next.setOnClickListener(v -> { page[0]++; render.run(); });
        filter.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) { }
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) { page[0] = 0; render.run(); }
            @Override public void afterTextChanged(Editable s) { }
        });
        render.run();
        new AlertDialog.Builder(this).setTitle(table.optString("title", "Interactive table"))
            .setView(panel).setPositiveButton("Close", null).show();
    }

    private static String tableCellText(JSONArray row, int column) {
        Object value = row.opt(column);
        if (value == null || value == JSONObject.NULL) return "";
        if (value instanceof Boolean) return Boolean.TRUE.equals(value) ? "Yes" : "No";
        return value.toString();
    }

    private void renderTypelessReply(LinearLayout target, String run, String body, int committed) {
        if (target == null) return;
        MobileTheme.renderTypelessContent(this, theme, target, body, (tv, segment, segStart) -> {
            int segCommitted = Math.max(0, Math.min(segment.length(), committed - segStart));
            renderReplyLinks(tv, run, segment, segCommitted);
        }, () -> message("Copied to clipboard"));
    }

    private long lastRevealScrollMs;
    private int runPollIntervalMs = 2000;

    private void updateStreamingReply(String run, String body, int committed, boolean streaming) {
        if (replyCards == null) return;
        if (!Objects.equals(revealRunId, run)) {
            revealRunId = run;
            revealedReplyBody = "";
        }
        revealTargetBody = body == null ? "" : body;
        revealCommittedLength = committed;

        int remaining = revealTargetBody.length() - revealedReplyBody.length();
        boolean smoothTailFinish = !streaming && !revealedReplyBody.isEmpty()
            && revealTargetBody.startsWith(revealedReplyBody) && remaining > 0 && remaining <= 600;
        if ((!streaming && !smoothTailFinish) || revealTargetBody.isEmpty() || !revealTargetBody.startsWith(revealedReplyBody)
            || remaining > 1200) {
            if (revealTick != null) {
                main.removeCallbacks(revealTick);
                revealTick = null;
            }
            boolean follow = conversation != null && conversation.nearEnd();
            revealedReplyBody = revealTargetBody;
            lastTargetUpdateMs = System.currentTimeMillis();
            renderTypelessReply(replyCards, run, revealedReplyBody, revealCommittedLength);
            if (follow && conversation != null) {
                conversation.scroll.post(conversation::toEnd);
            }
            return;
        }

        if (revealedReplyBody.equals(revealTargetBody)) return;
        lastTargetUpdateMs = System.currentTimeMillis();
        if (revealTick == null) {
            revealTick = new Runnable() {
                @Override public void run() {
                    revealTick = null;
                    if (replyCards == null || !replyCards.isAttachedToWindow()) return;
                    if (revealedReplyBody.length() >= revealTargetBody.length()) {
                        revealedReplyBody = revealTargetBody;
                        return;
                    }
                    String delta = revealTargetBody.substring(revealedReplyBody.length());
                    String chunk = nextStreamingRevealChunk(delta, revealedReplyBody.isEmpty(), lastTargetUpdateMs);
                    revealedReplyBody = revealTargetBody.substring(0, revealedReplyBody.length() + chunk.length());
                    boolean follow = conversation != null && conversation.nearEnd();
                    renderTypelessReply(replyCards, revealRunId, revealedReplyBody,
                        Math.min(revealCommittedLength, revealedReplyBody.length()));
                    long now = System.currentTimeMillis();
                    if (follow && (chunk.indexOf('\n') >= 0 || now - lastRevealScrollMs >= 140
                        || revealedReplyBody.length() >= revealTargetBody.length())) {
                        lastRevealScrollMs = now;
                        conversation.toEnd();
                    }
                    if (revealedReplyBody.length() < revealTargetBody.length()) {
                        revealTick = this;
                        main.postDelayed(this, 32);
                    }
                }
            };
            main.post(revealTick);
        }
    }

    private static String nextStreamingRevealChunk(String delta, boolean firstChunk, long lastTargetMs) {
        if (delta.length() <= 3) return delta;
        if (firstChunk) {
            int start = 0;
            while (start < delta.length() && Character.isWhitespace(delta.charAt(start))) start++;
            int count = Math.min(4, delta.codePointCount(start, delta.length()));
            int end = start + (count > 0 ? Character.offsetByCodePoints(delta, start, count) - start : 0);
            return delta.substring(0, Math.max(1, end));
        }
        if (delta.contains("```")) {
            int cut = delta.indexOf("```");
            if (cut > 0) return delta.substring(0, cut);
        }
        int backlog = delta.length();
        if (backlog > 120) {
            int target = Math.min(28, Math.max(8, backlog / 12));
            return takeBoundaryChunk(delta, Math.max(4, target - 4), target);
        }
        long since = System.currentTimeMillis() - lastTargetMs;
        if (since < 40 || backlog >= 24) return takeBoundaryChunk(delta, 4, 12);
        if (since < 80 || backlog >= 8) return takeBoundaryChunk(delta, 2, 6);
        int end = Math.min(delta.length(), Character.offsetByCodePoints(delta, 0, Math.min(3, delta.codePointCount(0, delta.length()))));
        return delta.substring(0, end);
    }

    private static String takeBoundaryChunk(String delta, int minChars, int maxChars) {
        if (delta.length() <= maxChars) return delta;
        int limit = Math.min(delta.length(), maxChars);
        for (int i = Math.max(0, minChars - 1); i < limit; i++) {
            char c = delta.charAt(i);
            if (c == ' ' || c == '\n' || c == '\t' || c == '.' || c == ',' || c == '!' || c == '?'
                || c == ';' || c == ':' || c == '，' || c == '。' || c == '！' || c == '？'
                || c == '；' || c == '：') {
                return delta.substring(0, i + 1);
            }
        }
        if (Character.isHighSurrogate(delta.charAt(limit - 1)) && limit > 1) limit--;
        return delta.substring(0, limit);
    }

    private void toggleVoiceInput(EditText target, ImageButton mic) {
        if (voiceRecognizer != null) {
            stopVoiceInput();
            return;
        }
        voiceTargetInput = target;
        voiceMicButton = mic;
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            pendingVoiceStart = () -> startVoiceInput(target, mic);
            requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, ALLOW_VOICE_INPUT);
            return;
        }
        startVoiceInput(target, mic);
    }

    private void startVoiceInput(EditText target, ImageButton mic) {
        voiceTargetInput = target;
        voiceMicButton = mic;
        if (!SpeechRecognizer.isRecognitionAvailable(this)) {
            launchVoiceIntentFallback();
            return;
        }
        try {
            final String baseText = target.getText().toString().trim();
            SpeechRecognizer recognizer = SpeechRecognizer.createSpeechRecognizer(this);
            voiceRecognizer = recognizer;
            mic.setImageTintList(actionInk(ACTION));
            mic.setContentDescription("Stop voice input");
            message("Listening…");
            recognizer.setRecognitionListener(new RecognitionListener() {
                private void applySpoken(Bundle results) {
                    if (results == null || voiceTargetInput == null || !voiceTargetInput.isAttachedToWindow()) return;
                    ArrayList<String> list = results.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION);
                    if (list == null || list.isEmpty()) return;
                    String spoken = list.get(0).trim();
                    if (spoken.isEmpty()) return;
                    String combined = baseText.isEmpty() ? spoken : baseText + " " + spoken;
                    voiceTargetInput.setText(combined);
                    voiceTargetInput.setSelection(combined.length());
                }

                @Override public void onReadyForSpeech(Bundle params) { }
                @Override public void onBeginningOfSpeech() { }
                @Override public void onRmsChanged(float rmsdB) { }
                @Override public void onBufferReceived(byte[] buffer) { }
                @Override public void onEndOfSpeech() { message(""); }
                @Override public void onError(int error) {
                    stopVoiceInput();
                    if (error == SpeechRecognizer.ERROR_RECOGNIZER_BUSY || error == SpeechRecognizer.ERROR_CLIENT) {
                        launchVoiceIntentFallback();
                    } else if (error != SpeechRecognizer.ERROR_NO_MATCH && error != SpeechRecognizer.ERROR_SPEECH_TIMEOUT) {
                        message("Voice recognition unavailable (" + error + ").");
                    } else {
                        message("");
                    }
                }
                @Override public void onResults(Bundle results) {
                    applySpoken(results);
                    stopVoiceInput();
                }
                @Override public void onPartialResults(Bundle partialResults) { applySpoken(partialResults); }
                @Override public void onEvent(int eventType, Bundle params) { }
            });
            Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
            intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
            intent.putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true);
            intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE, Locale.getDefault().toLanguageTag());
            recognizer.startListening(intent);
        } catch (Exception ignored) {
            stopVoiceInput();
            launchVoiceIntentFallback();
        }
    }

    private void stopVoiceInput() {
        boolean wasActive = voiceRecognizer != null;
        if (voiceMicButton != null) {
            voiceMicButton.setImageTintList(actionInk(NOTE));
            voiceMicButton.setContentDescription("Voice input");
        }
        if (voiceRecognizer != null) {
            try { voiceRecognizer.stopListening(); } catch (Exception ignored) { }
            try { voiceRecognizer.destroy(); } catch (Exception ignored) { }
            voiceRecognizer = null;
        }
        if (wasActive) message("");
    }

    private void launchVoiceIntentFallback() {
        try {
            Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
            intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
            intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE, Locale.getDefault().toLanguageTag());
            intent.putExtra(RecognizerIntent.EXTRA_PROMPT, "Speak your task…");
            startActivityForResult(intent, VOICE_INPUT);
        } catch (ActivityNotFoundException error) {
            message("No speech input service is installed on this phone.");
        }
    }

    private void renderReplyLinks(TextView reply, String run, String body, int committed) {
        Matcher matches = SOURCE_LINK.matcher(body).region(0, committed);
        SpannableStringBuilder shown = new SpannableStringBuilder();
        boolean hasLinks = false;
        int before = 0;
        while (matches.find()) {
            hasLinks = true;
            shown.append(body, before, matches.start());
            int start = shown.length();
            shown.append(matches.group(1).replace("\\[", "[").replace("\\]", "]"));
            String reference = matches.group(2);
            shown.setSpan(new ClickableSpan() {
                @Override public void onClick(View view) { openSource(run, reference); }
            }, start, shown.length(), SpannableStringBuilder.SPAN_EXCLUSIVE_EXCLUSIVE);
            before = matches.end();
        }
        shown.append(body, before, body.length());
        SpannableStringBuilder formatted = MobileTheme.formatInlineMarkdown(shown, theme);
        reply.setMovementMethod(hasLinks ? LinkMovementMethod.getInstance() : ArrowKeyMovementMethod.getInstance());
        reply.setText(formatted);
    }

    private void openSource(String run, String reference) {
        if (run == null) return;
        openSourcePath(EdgeClient.sourcePath(run, reference), null);
    }

    private void openSourcePath(String path, Runnable openRun) {
        EdgeClient client = edge;
        ScrollView scroll = new ScrollView(this);
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(24), dp(4), dp(24), dp(12));
        scroll.addView(content);
        TextView location = text(content, "Opening source…", 15, NOTE, true);
        location.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        AlertDialog dialog = new AlertDialog.Builder(this).setTitle("Source").setView(scroll)
            .setNegativeButton("Close", null).show();
        AtomicBoolean closed = new AtomicBoolean();
        dialog.setOnDismissListener(ignored -> closed.set(true));
        Consumer<Exception> failed = error -> showSourceError(dialog, location, error);
        fetch(() -> client.get(path), source -> {
            dialog.setTitle(source.optString("name", "Source"));
            JSONObject origin = source.optJSONObject("location");
            location.setText(sourceLocation(source, origin));
            String format = source.optString("format");
            if (FilensPreview.available() && source.optBoolean("preview") && EdgeClient.documentMime(format) != null) {
                String name = source.optString("name", "Source");
                button(content, "Preview original", () -> openFilensDocument(path + "&file=true", name, format, null));
            }
            int pageNumber = origin != null && "page".equals(origin.optString("kind")) ? origin.optInt("page") : 0;
            if (pageNumber > 0 && source.optBoolean("preview") && "pdf".equals(source.optString("format"))) {
                LinearLayout preview = new LinearLayout(this);
                preview.setOrientation(LinearLayout.VERTICAL);
                content.addView(preview);
                Button open = button(preview, "View page " + pageNumber, () -> { });
                TextView loading = text(preview, "", 15, NOTE, false);
                loading.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
                loading.setVisibility(View.GONE);
                open.setOnClickListener(v -> {
                    open.setEnabled(false);
                    loading.setText("Opening page…");
                    loading.setVisibility(View.VISIBLE);
                    fetch(() -> client.sourcePage(path, pageNumber, getCacheDir(), closed::get), bitmap -> {
                        preview.removeAllViews();
                        addImagePreview(preview, bitmap, "PDF page " + pageNumber);
                    }, null, dialog::isShowing, error -> {
                        open.setEnabled(true);
                        showSourceError(dialog, loading, error);
                    });
                });
            }
            String excerpt = source.getString("text");
            TextView original = text(content, source.optBoolean("truncated") ? excerpt + "…" : excerpt, 17, INK, false);
            original.setTextIsSelectable(true);
            if (openRun != null) button(content, "Open source run", () -> {
                dialog.dismiss();
                openRun.run();
            });
        }, null, dialog::isShowing, failed);
    }

    private static String sourceLocation(JSONObject source, JSONObject origin) {
        if (origin != null) {
            switch (origin.optString("kind")) {
                case "page": return "Page " + origin.optInt("page");
                case "slide": return "Slide " + origin.optInt("slide");
                case "cell": return origin.optString("sheet") + " · " + origin.optString("cell");
                default: break;
            }
        }
        return "Line " + source.optInt("line");
    }

    private void showSourceError(Dialog dialog, TextView state, Exception error) {
        if (error instanceof EdgeClient.Failure) {
            int status = ((EdgeClient.Failure) error).status;
            if (status == 401) {
                dialog.dismiss();
                report(error);
                return;
            }
            if (status == 404) {
                state.setText("This source is no longer available.");
                return;
            }
            if (status == 200 || status == 206) {
                state.setText(error.getMessage());
                return;
            }
        }
        state.setText("Could not open the source. Try again.");
    }

    private void openImage(String name, EdgeClient client, Task<Bitmap> load) {
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(24), 0, dp(24), 0);
        TextView loading = text(content, "Opening image…", 16, NOTE, false);
        loading.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        AlertDialog dialog = new AlertDialog.Builder(this).setTitle(name).setView(content)
            .setNegativeButton("Close", null).show();
        fetch(() -> {
            try { return load.run(); }
            catch (EdgeClient.Failure error) { if (error.status == 401) throw error; }
            catch (IOException ignored) { }
            return null;
        }, image -> {
            if (image == null) {
                loading.setText("Could not open this image. Close and try again.");
                return;
            }
            loading.setVisibility(View.GONE);
            addImagePreview(content, image, name);
        }, () -> { if (edge != client) dialog.dismiss(); }, dialog::isShowing);
    }

    private void addImagePreview(LinearLayout content, Bitmap image, String name) {
        ImageView preview = new ImageView(this);
        preview.setContentDescription(name);
        preview.setAdjustViewBounds(true);
        preview.setMaxHeight(getResources().getDisplayMetrics().heightPixels * 2 / 3);
        preview.setImageBitmap(image);
        content.addView(preview, new LinearLayout.LayoutParams(-1, -2));
    }

    private void openVideo(String run, String name, int number) {
        EdgeClient client = edge;
        int view = viewId;
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(24), dp(8), dp(24), 0);
        TextView loading = text(content, "Opening video…", 16, INK, false);
        loading.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        VideoView player = new VideoView(this);
        player.setContentDescription(name);
        player.setVisibility(View.GONE);
        LinearLayout.LayoutParams mediaSize = new LinearLayout.LayoutParams(-1,
            Math.min(dp(280), getResources().getDisplayMetrics().heightPixels / 3));
        mediaSize.gravity = Gravity.CENTER_HORIZONTAL;
        content.addView(player, mediaSize);
        MediaController controls = new MediaController(this);
        player.setMediaController(controls);
        AlertDialog dialog = new AlertDialog.Builder(this).setTitle(name).setView(content)
            .setNegativeButton("Close", null).show();
        AtomicBoolean closed = new AtomicBoolean(false);
        BooleanSupplier current = () -> !closed.get() && !isDestroyed() && view == viewId && client == edge;
        File[] downloaded = new File[1];
        dialog.setOnDismissListener(ignored -> {
            closed.set(true);
            controls.hide();
            player.stopPlayback();
            if (downloaded[0] != null) downloaded[0].delete();
        });
        player.setOnPreparedListener(media -> {
            if (!current.getAsBoolean()) { dialog.dismiss(); return; }
            loading.setVisibility(View.GONE);
            player.start();
            controls.show(3000);
        });
        player.setOnErrorListener((media, what, extra) -> {
            player.setVisibility(View.GONE);
            loading.setText("Could not play this video.");
            loading.setVisibility(View.VISIBLE);
            return true;
        });
        net.execute(() -> {
            File pending = null;
            try {
                pending = File.createTempFile("video-preview-", ".mp4", getCacheDir());
                client.downloadPreview("runs/" + run + "/artifacts/" + number, EdgeClient.VIDEO_MIME, pending, closed::get);
                File file = pending;
                main.post(() -> {
                    if (!current.getAsBoolean()) { file.delete(); return; }
                    downloaded[0] = file;
                    player.setVisibility(View.VISIBLE);
                    player.setVideoPath(file.getAbsolutePath());
                });
            } catch (Exception error) {
                if (pending != null) pending.delete();
                main.post(() -> {
                    if (!current.getAsBoolean()) return;
                    if (error instanceof EdgeClient.Failure && ((EdgeClient.Failure) error).status == 401) {
                        dialog.dismiss();
                        report(error);
                    } else {
                        loading.setText(error.getMessage() == null ? "Could not open the video." : error.getMessage());
                    }
                });
            }
        });
    }

    private void openDocumentArtifact(String run, String name, String format, int number) {
        String path = "runs/" + run + "/artifacts/" + number;
        if (FilensPreview.available()) openFilensDocument(path, name, format, () -> openDocumentText(path, name, format));
        else openDocumentText(path, name, format);
    }

    private void openFilensDocument(String path, String name, String format, Runnable textPreview) {
        EdgeClient client = edge;
        String mime = EdgeClient.documentMime(format);
        int view = viewId;
        AtomicBoolean closed = new AtomicBoolean();
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setBackgroundColor(BACKGROUND);
        Dialog dialog = new Dialog(this, android.R.style.Theme_Material_Light_NoActionBar);
        dialog.setContentView(content);
        LinearLayout header = new LinearLayout(this);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setPadding(dp(12), 0, dp(8), 0);
        content.addView(header);
        quiet(header, "Close", dialog::dismiss);
        TextView title = text(header, name, 18, INK, true);
        title.setLayoutParams(new LinearLayout.LayoutParams(0, -2, 1));
        title.setSingleLine();
        title.setEllipsize(android.text.TextUtils.TruncateAt.END);
        Button options = quiet(header, "⋯", () -> { });
        options.setContentDescription("File options");
        options.setGravity(Gravity.CENTER);
        TextView status = text(content, "Opening FiLens preview…", 16, NOTE, false);
        status.setPadding(dp(20), dp(8), dp(20), dp(8));
        status.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        File[] preview = {null};
        dialog.setOnDismissListener(ignored -> {
            closed.set(true);
            if (preview[0] != null) preview[0].delete();
        });
        options.setOnClickListener(anchor -> {
            PopupMenu menu = new PopupMenu(this, anchor);
            if (textPreview != null) {
                menu.getMenu().add("Read text").setOnMenuItemClickListener(item -> {
                    dialog.dismiss();
                    textPreview.run();
                    return true;
                });
            }
            menu.getMenu().add("Open in app").setEnabled(preview[0] != null).setOnMenuItemClickListener(item -> {
                File file = preview[0];
                if (file == null) return false;
                Intent intent = new Intent(Intent.ACTION_VIEW)
                    .setDataAndType(OfficePreviewProvider.uri(this, file, name), mime)
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                try {
                    startActivity(intent);
                    preview[0] = null;
                    dialog.dismiss();
                } catch (ActivityNotFoundException | SecurityException unavailable) {
                    status.setText("Could not open this file in another app.");
                    status.setVisibility(View.VISIBLE);
                }
                return true;
            });
            menu.show();
        });
        dialog.show();
        Window window = dialog.getWindow();
        if (window != null) {
            window.setLayout(-1, -1);
            if (Build.VERSION.SDK_INT >= 30) {
                window.setDecorFitsSystemWindows(false);
                android.view.WindowInsetsController bars = window.getInsetsController();
                if (bars != null) {
                    int light = android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                        | android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                    bars.setSystemBarsAppearance(light, light);
                }
                content.setOnApplyWindowInsetsListener((root, insets) -> {
                    android.graphics.Insets safe = insets.getInsets(WindowInsets.Type.systemBars()
                        | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                    root.setPadding(safe.left, safe.top, safe.right, safe.bottom);
                    return insets;
                });
                content.requestApplyInsets();
            }
        }
        net.execute(() -> {
            File pending = null;
            try {
                pending = OfficePreviewProvider.create(this, format);
                client.downloadPreview(path, mime, pending, closed::get);
                File file = pending;
                main.post(() -> {
                    if (closed.get() || isDestroyed() || view != viewId || client != edge) { file.delete(); return; }
                    preview[0] = file;
                    String fileName = name.toLowerCase(Locale.ROOT).endsWith("." + format) ? name : "Mocon." + format;
                    View viewer = FilensPreview.open(this, Uri.fromFile(file), fileName,
                        () -> status.setVisibility(View.GONE), error -> {
                        status.setText(error);
                        status.setVisibility(View.VISIBLE);
                    });
                    content.addView(viewer, new LinearLayout.LayoutParams(-1, 0, 1));
                });
            } catch (Exception error) {
                if (pending != null) pending.delete();
                main.post(() -> {
                    if (closed.get() || isDestroyed() || view != viewId || client != edge) return;
                    showSourceError(dialog, status, error);
                });
            }
        });
    }

    private void openDocumentText(String path, String name, String format) {
        EdgeClient client = edge;
        String mime = EdgeClient.documentMime(format);
        int view = viewId;
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(24), dp(8), dp(24), 0);
        TextView preview = text(content, "Opening document…", 16, INK, false);
        preview.setTextIsSelectable(true);
        preview.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        TextView status = text(content, "", 14, NOTE, false);
        status.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        ScrollView scroll = new ScrollView(this);
        scroll.addView(content);
        AlertDialog dialog = new AlertDialog.Builder(this).setTitle(name).setView(scroll)
            .setPositiveButton("Open in app", null).setNegativeButton("Close", null).show();
        AtomicBoolean closed = new AtomicBoolean(false);
        dialog.setOnDismissListener(ignored -> closed.set(true));
        BooleanSupplier current = () -> !closed.get() && !isDestroyed() && view == viewId && client == edge;
        Consumer<Exception> failure = error -> {
            if (error instanceof EdgeClient.Failure && ((EdgeClient.Failure) error).status == 401) {
                dialog.dismiss();
                report(error);
            } else {
                status.setText(error.getMessage() == null ? "Could not open the document." : error.getMessage());
            }
        };
        fetch(() -> client.get(path + "?text=true"), result -> preview.setText(result.getString("text")),
            null, current, error -> {
                preview.setText("");
                failure.accept(error);
            });
        Button open = dialog.getButton(AlertDialog.BUTTON_POSITIVE);
        open.setOnClickListener(ignored -> {
            open.setEnabled(false);
            status.setText("Opening original file…");
            net.execute(() -> {
                File pending = null;
                try {
                    pending = OfficePreviewProvider.create(this, format);
                    client.downloadPreview(path, mime, pending, closed::get);
                    File file = pending;
                    main.post(() -> {
                        if (!current.getAsBoolean()) { file.delete(); return; }
                        Intent intent = new Intent(Intent.ACTION_VIEW)
                            .setDataAndType(OfficePreviewProvider.uri(this, file, name), mime)
                            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                        try {
                            startActivity(intent);
                            dialog.dismiss();
                        } catch (ActivityNotFoundException unavailable) {
                            file.delete();
                            status.setText("No compatible viewer is installed. You can read the preview here.");
                            open.setEnabled(true);
                        } catch (RuntimeException error) {
                            file.delete();
                            failure.accept(error);
                            open.setEnabled(true);
                        }
                    });
                } catch (Exception error) {
                    if (pending != null) pending.delete();
                    main.post(() -> {
                        if (!current.getAsBoolean()) return;
                        failure.accept(error);
                        open.setEnabled(true);
                    });
                }
            });
        });
    }

    private void action(String path, JSONObject data) {
        EdgeClient client = edge;
        String run = activeRun;
        if (run == null) return;
        String key = UUID.randomUUID().toString();
        boolean prepareModel = client.isPersonal() && !"cancel".equals(path) && !"select_reply".equals(path);
        if (prepareModel) message("Preparing the on-device model…");
        fetch(() -> {
            if (prepareModel) local.awaitPersonalModel(client, () -> foreground && edge == client);
            return client.post("runs/" + run + "/" + path, data, key);
        },
            snapshot -> { message(""); renderRun(snapshot); }, null);
    }

    private String retrySource;
    private String retryKey;

    private void replaceRun(View button, String operation) {
        String source = activeRun;
        if (source == null) return;
        String request = source + "/" + operation;
        if (!request.equals(retrySource)) {
            retrySource = request;
            retryKey = UUID.randomUUID().toString();
        }
        String key = retryKey;
        EdgeClient client = edge;
        button.setEnabled(false);
        fetch(() -> {
            if (client.isPersonal()) local.awaitPersonalModel(client, () -> foreground && edge == client);
            return client.post("runs/" + request, new JSONObject(), key);
        }, result -> {
            retrySource = null;
            retryKey = null;
            if (conversation != null) {
                openLatest(conversation, result);
                renderRun(result);
                conversation.toEnd();
                watchConversation(conversation);
            } else showRun(result.getString("task_id"), EdgeClient.id(result));
        }, () -> button.setEnabled(true), () -> source.equals(activeRun));
    }

    private static Set<Integer> artifactNumbers(JSONArray numbers) {
        Set<Integer> result = new HashSet<>();
        for (int i = 0; numbers != null && i < numbers.length(); i++) result.add(numbers.optInt(i));
        return result;
    }

    private void answer(JSONObject question) {
        long id = question.optLong("id");
        String qText = question.optString("text");
        JSONArray fields = question.optJSONArray("fields");
        JSONArray choices = question.optJSONArray("options");
        JSONArray plan = question.optJSONArray("plan");
        boolean artifactReview = !artifactNumbers(question.optJSONArray("review_artifacts")).isEmpty();
        if (fields != null && fields.length() > 0) {
            AlertDialog.Builder dialog = new AlertDialog.Builder(this).setTitle(qText);
            answerForm(dialog, id, fields);
            return;
        }
        final Dialog[] sheetRef = new Dialog[1];
        sheetRef[0] = MobileSheet.show(this, theme, qText, null, false, body -> {
            if (artifactReview || (plan != null && plan.length() > 0)) {
                for (int index = 0; plan != null && index < plan.length(); index++) {
                    text(body, (index + 1) + ". " + plan.optString(index), 14, INK, false)
                        .setPadding(0, dp(3), 0, dp(3));
                }
                primary(body, artifactReview ? MobileSheet.t("确认结果", "Approve result") : MobileSheet.t("确认执行", "Approve"), () -> {
                    if (sheetRef[0] != null) sheetRef[0].dismiss();
                    answerValue(id, answerPlan("approve", ""));
                });
                button(body, MobileSheet.t("提出修改意见", "Request changes"), () -> {
                    if (sheetRef[0] != null) sheetRef[0].dismiss();
                    requestPlanChanges(id);
                });
            } else if (choices != null && choices.length() > 0) {
                String[] labels = new String[choices.length()];
                for (int index = 0; index < choices.length(); index++) labels[index] = choices.optString(index);
                if (question.optBoolean("multi_select")) {
                    boolean[] selected = new boolean[labels.length];
                    for (int i = 0; i < labels.length; i++) {
                        int idx = i;
                        CheckBox cb = new CheckBox(this);
                        cb.setText(labels[i]);
                        cb.setTextColor(INK);
                        cb.setTextSize(15);
                        cb.setMinimumHeight(dp(44));
                        cb.setOnCheckedChangeListener((b, isChecked) -> selected[idx] = isChecked);
                        body.addView(cb);
                    }
                    primary(body, MobileSheet.t("发送选择", "Send answer"), () -> {
                        JSONArray values = new JSONArray();
                        for (int i = 0; i < labels.length; i++) if (selected[i]) values.put(labels[i]);
                        if (values.length() == 0) return;
                        if (sheetRef[0] != null) sheetRef[0].dismiss();
                        answerValue(id, values);
                    });
                } else {
                    for (String opt : labels) {
                        Button optBtn = button(body, opt, () -> {
                            if (sheetRef[0] != null) sheetRef[0].dismiss();
                            answerValue(id, opt);
                        });
                        optBtn.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
                        buttonSurface(optBtn, theme.surfaceAlt, INK, theme.border);
                    }
                }
            } else {
                EditText edit = new EditText(this);
                edit.setHint(MobileSheet.t("输入你的回复…", "Your answer…"));
                edit.setHintTextColor(theme.muted);
                edit.setTextColor(INK);
                edit.setTextSize(15);
                edit.setBackground(actionSurface(theme.surfaceAlt, theme.border, 16));
                edit.setPadding(dp(14), dp(12), dp(14), dp(12));
                LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
                lp.bottomMargin = dp(12);
                body.addView(edit, lp);
                primary(body, MobileSheet.t("发送回复", "Send answer"), () -> {
                    String value = edit.getText().toString().trim();
                    if (value.isEmpty()) return;
                    if (sheetRef[0] != null) sheetRef[0].dismiss();
                    answerValue(id, value);
                });
                MobileSheet.showKeyboard(this, edit);
            }
        });
    }

    private void answerForm(AlertDialog.Builder builder, long id, JSONArray fields) {
        EdgeClient client = edge;
        String run = activeRun;
        if (run == null) return;

        ScrollView scroll = new ScrollView(this);
        LinearLayout content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(24), dp(8), dp(24), dp(12));
        scroll.addView(content);
        List<View> inputs = new ArrayList<>();
        for (int i = 0; i < fields.length(); i++) {
            JSONObject field = fields.optJSONObject(i);
            String kind = field.optString("kind");
            String label = field.optString("label");
            TextView caption = text(content, field.optBoolean("required") ? label + " (required)" : label,
                15, INK, true);
            View input;
            if ("boolean".equals(kind) || "select".equals(kind)) {
                List<String> options = new ArrayList<>();
                options.add("Choose an option");
                if ("boolean".equals(kind)) {
                    options.add("Yes");
                    options.add("No");
                } else {
                    JSONArray available = field.optJSONArray("options");
                    for (int j = 0; available != null && j < available.length(); j++) options.add(available.optString(j));
                }
                Spinner picker = new Spinner(this);
                ArrayAdapter<String> adapter = new ArrayAdapter<>(this, android.R.layout.simple_spinner_item, options);
                adapter.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
                picker.setAdapter(adapter);
                input = picker;
            } else {
                EditText edit = new EditText(this);
                edit.setSingleLine(true);
                if ("integer".equals(kind)) edit.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_SIGNED);
                input = edit;
            }
            input.setId(View.generateViewId());
            input.setMinimumHeight(dp(48));
            caption.setLabelFor(input.getId());
            content.addView(input);
            inputs.add(input);
        }
        TextView state = text(content, "", 15, NOTE, false);
        state.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        AlertDialog dialog = builder.setView(scroll).setNegativeButton("Close", null)
            .setPositiveButton("Submit form", null).show();
        Button submit = dialog.getButton(AlertDialog.BUTTON_POSITIVE);
        submit.setOnClickListener(new View.OnClickListener() {
            private String lastBody;
            private String key;

            @Override public void onClick(View view) {
                try {
                    JSONObject values = new JSONObject();
                    for (int i = 0; i < inputs.size(); i++) {
                        JSONObject field = fields.getJSONObject(i);
                        String kind = field.getString("kind");
                        View input = inputs.get(i);
                        Object value = null;
                        if (input instanceof EditText) {
                            EditText edit = (EditText) input;
                            String entered = edit.getText().toString().trim();
                            if (!entered.isEmpty()) {
                                if ("integer".equals(kind)) {
                                    try { value = Long.parseLong(entered); }
                                    catch (NumberFormatException error) {
                                        edit.setError("Enter a whole number in the 64-bit range.");
                                        edit.requestFocus();
                                        return;
                                    }
                                } else {
                                    if (entered.getBytes(StandardCharsets.UTF_8).length > 512) {
                                        edit.setError("Use at most 512 bytes.");
                                        edit.requestFocus();
                                        return;
                                    }
                                    value = entered;
                                }
                            }
                        } else {
                            int selected = ((Spinner) input).getSelectedItemPosition();
                            if (selected > 0) value = "boolean".equals(kind)
                                ? selected == 1 : field.getJSONArray("options").getString(selected - 1);
                        }
                        if (value == null && field.optBoolean("required")) {
                            state.setText("Complete " + field.getString("label") + ".");
                            input.requestFocus();
                            return;
                        }
                        if (value != null) values.put(field.getString("id"), value);
                    }
                    JSONObject body = new JSONObject().put("id", id).put("answer", new JSONObject().put("fields", values));
                    String encoded = body.toString();
                    if (!encoded.equals(lastBody)) {
                        lastBody = encoded;
                        key = UUID.randomUUID().toString();
                    }
                    String requestKey = key;
                    submit.setEnabled(false);
                    state.setText("Submitting…");
                    fetch(() -> client.post("runs/" + run + "/answer", body, requestKey), result -> {
                        dialog.dismiss();
                        message("");
                        renderRun(result);
                    }, () -> submit.setEnabled(true), () -> run.equals(activeRun), error -> {
                        if (error instanceof EdgeClient.Failure && ((EdgeClient.Failure) error).status == 401) {
                            dialog.dismiss();
                            report(error);
                        } else {
                            state.setText(error.getMessage() == null ? "Could not submit the form." : error.getMessage());
                        }
                    });
                } catch (org.json.JSONException error) {
                    state.setText("Could not read the form fields.");
                }
            }
        });
    }

    private JSONObject answerPlan(String action, String feedback) {
        JSONObject answer = new JSONObject();
        try {
            answer.put("action", action);
            if (!feedback.isEmpty()) answer.put("feedback", feedback);
        } catch (org.json.JSONException error) { throw new IllegalStateException(error); }
        return answer;
    }

    private void requestPlanChanges(long id) {
        EditText edit = new EditText(this);
        edit.setHint("What should change?");
        new AlertDialog.Builder(this).setTitle("Request changes").setView(edit)
            .setPositiveButton("Send changes", (dialog, which) -> {
                String changes = edit.getText().toString().trim();
                if (!changes.isEmpty()) answerValue(id, answerPlan("revise", changes));
            }).setNegativeButton("Close", null).show();
    }

    private void answerValue(long id, Object value) {
        try { action("answer", new JSONObject().put("id", id).put("answer", value)); }
        catch (Exception error) { report(error); }
    }

    private void chooseExecutor(JSONObject observed, Button control) {
        if (handingOff) return;
        control.setEnabled(false);
        message("Finding available devices…");
        final EdgeClient client = edge;
        fetch(() -> client.get("workers"), response -> {
            message("");
            JSONObject executor = observed.optJSONObject("executor");
            String current = executor == null ? "" : executor.optString("device_id");
            String model = observed.optString("model");
            JSONArray images = observed.optJSONArray("image_attachments");
            List<String> ids = new ArrayList<>();
            List<String> labels = new ArrayList<>();
            if (!client.deviceId.equals(current)) {
                ids.add(client.deviceId);
                labels.add("Continue on this phone");
            }
            if (!"home".equals(current)) {
                ids.add("home");
                labels.add("Home node");
            }
            JSONArray workers = response.getJSONArray("workers");
            workerNames.clear();
            for (int index = 0; index < workers.length(); index++) {
                JSONObject worker = workers.getJSONObject(index);
                JSONObject device = worker.getJSONObject("device");
                String id = EdgeClient.id(device);
                String label = device.optString("name", "Paired device");
                workerNames.put(id, label);
                if (id.equals(client.deviceId) || id.equals(current)) continue;
                JSONObject models = worker.optJSONObject("models");
                if (models != null && !model.isEmpty()
                    && (!models.has(model) || (images != null && images.length() > 0 && !models.optBoolean(model)))) continue;
                ids.add(id);
                labels.add(label);
            }
            Dialog picker = new Dialog(this);
            picker.requestWindowFeature(Window.FEATURE_NO_TITLE);
            picker.setCanceledOnTouchOutside(true);
            LinearLayout choices = new LinearLayout(this);
            choices.setOrientation(LinearLayout.VERTICAL);
            choices.setPadding(dp(20), dp(12), dp(20), dp(12));
            choices.setBackground(surface(WHITE, 22, BORDER));
            TextView title = text(choices, "Choose a device", 23, INK, true);
            if (Build.VERSION.SDK_INT >= 28) {
                choices.setAccessibilityPaneTitle("Choose a device");
                title.setAccessibilityHeading(true);
            }
            for (int index = 0; index < labels.size(); index++) {
                String target = ids.get(index);
                Button choice = button(choices, labels.get(index), () -> {
                    picker.dismiss();
                    if (target.equals(client.deviceId)) transferToPhone(observed);
                    else transfer(observed, target, false);
                });
                choice.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
            }
            quiet(choices, "Cancel", picker::dismiss);
            ScrollView list = new ScrollView(this);
            list.addView(choices);
            picker.setContentView(list);
            picker.show();
            Window window = picker.getWindow();
            if (window != null) {
                window.setBackgroundDrawable(new ColorDrawable(0));
                int width = Math.min(540, getResources().getConfiguration().screenWidthDp - 24);
                window.setLayout(dp(width), -2);
                window.setGravity(Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL);
            }
        }, () -> control.setEnabled(!handingOff), () -> control == executionChooser);
    }

    private void transferToPhone(JSONObject observed) {
        if (handingOff || !foreground) return;
        if (importing) {
            message("Wait for the backup model to finish importing, or choose another device.");
            return;
        }
        String alias = observed.optString("model");
        if (alias.isEmpty()) alias = "local";
        if (!alias.equals(workerAlias) || !local.running()) local.start(edge, alias, true);
        workerAlias = alias;
        transfer(observed, edge.deviceId, true);
    }

    private void transfer(JSONObject observed, String target, boolean waitForPhone) {
        String run = observed.optString("id");
        if (handingOff || !run.equals(activeRun)) return;
        EdgeClient client = edge;
        String execution = observed.optString("execution_id");
        String key = UUID.randomUUID().toString();
        handingOff = true;
        final int screen = viewId;
        final int lifecycle = lifecycleId;
        final String alias = workerAlias;
        if (executionChooser != null) executionChooser.setEnabled(false);
        if (waitForPhone) message("Starting the on-device model");
        else message("Handing off to " + ("home".equals(target) ? "the home node" : workerNames.getOrDefault(target, "the selected device")) + "…");
        fetch(() -> {
            if (waitForPhone) {
                long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(SystemModel.PREPARATION_SECONDS + 110);
                boolean ready = false;
                String shown = "";
                while (foreground && lifecycle == lifecycleId && screen == viewId && System.nanoTime() < until) {
                    if (local.starting()) {
                        String status = local.status();
                        if (!status.equals(shown)) {
                            shown = status;
                            main.post(() -> {
                                if (foreground && lifecycle == lifecycleId && screen == viewId && handingOff) {
                                    message(status);
                                }
                            });
                        }
                        Thread.sleep(500);
                        continue;
                    }
                    if (!local.running()) throw new IOException(local.status());
                    JSONArray available = client.get("workers").getJSONArray("workers");
                    for (int index = 0; index < available.length(); index++) {
                        JSONObject worker = available.getJSONObject(index);
                        if (EdgeClient.id(worker.getJSONObject("device")).equals(target)
                            && worker.getJSONObject("models").has(alias)) {
                            ready = true;
                            break;
                        }
                    }
                    if (ready) break;
                    Thread.sleep(500);
                }
                if (!ready) throw new IOException("The local worker is not ready.");
            }
            if (!foreground || lifecycle != lifecycleId || screen != viewId) throw new IOException("Handoff was stopped.");
            JSONObject current = execution.isEmpty() ? client.get("runs/" + run) : observed;
            if (!foreground || lifecycle != lifecycleId || screen != viewId) throw new IOException("Handoff was stopped.");
            JSONObject body = new JSONObject().put("target_device_id", target).put("expected_rev", current.getLong("revision"));
            if (!execution.isEmpty()) body.put("expected_execution", execution);
            return client.post("runs/" + run + "/handoff", body, key);
        }, snapshot -> { message(""); renderRun(snapshot); }, () -> {
            handingOff = false;
            if (executionChooser != null) executionChooser.setEnabled(true);
        });
    }

    private void pickModel() { pickModel(SELECT_MODEL); }

    private void configureLocalIntent() {
        if (!localIntent.installed()) {
            pickModel(SELECT_VALEN);
            return;
        }
        new AlertDialog.Builder(this).setTitle("Local workflow recommendation")
            .setItems(new String[]{"Replace VALEN model", "Remove VALEN model"}, (dialog, choice) -> {
                if (choice == 0) {
                    pickModel(SELECT_VALEN);
                } else if (!importing) {
                    fetch(() -> { localIntent.remove(); return true; }, removed -> message("Local recommendation model removed."), null);
                }
            }).setNegativeButton("Close", null).show();
    }

    private void pickModel(int request) {
        if (importing) {
            message("The new GGUF file is still being imported.");
            return;
        }
        Intent picker = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        picker.setType("*/*");
        picker.addCategory(Intent.CATEGORY_OPENABLE);
        startActivityForResult(picker, request);
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == SAVE_LIBRARY_SITE) {
            File staged = librarySiteToSave;
            librarySiteToSave = null;
            saveLibrarySite(staged, result == RESULT_OK && data != null ? data.getData() : null);
            return;
        }
        if (request == SELECT_LIBRARY_FILES) {
            Consumer<List<Uri>> picked = libraryFilesPicked;
            libraryFilesPicked = null;
            if (picked != null && result == RESULT_OK && data != null) {
                List<Uri> files = new ArrayList<>();
                ClipData clip = data.getClipData();
                if (clip != null) {
                    for (int i = 0; i < clip.getItemCount(); i++) {
                        Uri uri = clip.getItemAt(i).getUri();
                        if (uri != null && !files.contains(uri)) files.add(uri);
                    }
                } else if (data.getData() != null) files.add(data.getData());
                picked.accept(files);
            }
            return;
        }
        if (request == SELECT_DOCUMENT) {
            Consumer<Uri> picked = documentPicked;
            documentPicked = null;
            if (picked != null && result == RESULT_OK && data != null && data.getData() != null) picked.accept(data.getData());
            return;
        }
        if (request == SELECT_CONTACT_FIELD) {
            Consumer<Uri> picked = contactFieldPicked;
            contactFieldPicked = null;
            if (picked != null && result == RESULT_OK && data != null && data.getData() != null) picked.accept(data.getData());
            return;
        }
        if (request == TAKE_PHOTO || request == TAKE_RECORDING) {
            JSONObject requested = captureRequest;
            captureRequest = null;
            if (requested != null && result == RESULT_OK && data != null && edge != null
                && edge.home.equals(captureHome) && edge.deviceId.equals(captureDevice)
                && requested.optString("id").equals(data.getStringExtra(
                    request == TAKE_RECORDING ? RecordRequestActivity.REQUEST : ScanInvitationActivity.PHOTO_REQUEST))) {
                deliverCapture(requested);
            }
            return;
        }
        if (request == VOICE_INPUT && result == RESULT_OK && data != null) {
            ArrayList<String> matches = data.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS);
            if (matches != null && !matches.isEmpty() && voiceTargetInput != null && voiceTargetInput.isAttachedToWindow()) {
                String existing = voiceTargetInput.getText().toString();
                String spoken = matches.get(0).trim();
                String next = existing.isEmpty() ? spoken : existing.trim() + " " + spoken;
                voiceTargetInput.setText(next);
                voiceTargetInput.setSelection(next.length());
            }
            return;
        }
        if (request == SCAN_INVITE && result == RESULT_OK && data != null) {
            openInvitation(data.getStringExtra(ScanInvitationActivity.INVITE), true);
            return;
        }
        if ((request != SELECT_MODEL && request != SELECT_VALEN) || result != RESULT_OK || data == null || data.getData() == null) return;
        boolean intent = request == SELECT_VALEN;
        if (!intent) {
            workerAlias = null;
            local.stop();
        }
        importing = true;
        message("Importing GGUF model");
        fetch(() -> {
            try (InputStream input = getContentResolver().openInputStream(data.getData())) {
                if (input == null) throw new IOException("Could not open the selected file.");
                if (intent) localIntent.install(input);
                else local.importModel(input);
            } finally { main.post(() -> importing = false); }
            return true;
        }, ignored -> message(intent ? "Local recommendation is ready for text drafts."
            : "Model ready. Open a run to continue on this phone."), null);
    }
}
