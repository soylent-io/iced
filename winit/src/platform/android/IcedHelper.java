package rs.iced.android;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ComponentCallbacks2;
import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.os.Build;
import android.text.Editable;
import android.text.Selection;
import android.util.DisplayMetrics;
import android.util.TypedValue;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsAnimation;
import android.view.WindowInsetsController;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

import java.util.Arrays;
import java.util.List;

/**
 * The Java side of iced's Android shell: text input, insets, clipboard and
 * system bars for a NativeActivity.
 *
 * <p>iced loads it from a dex embedded in the app library. Rust calls its
 * public methods from any thread; they post UI work to the UI thread. The UI
 * thread reports back through the native methods, which only queue and wake
 * the iced event loop.
 */
public final class IcedHelper {
    // Deletes before and after bytes around iced's selection, then replaces
    // the selection with text, unless it is null.
    private static native void nativeReplace(int before, int after, String text);

    private static native void nativePreedit(String text, int selectionStart, int selectionEnd);

    // Presses and releases the key of an Android key code. Returns false
    // for keys iced doesn't map.
    private static native boolean nativeKey(int keyCode);

    private static native void nativeDismissed();

    // Physical pixels covered by the system bars and display cutouts, and by
    // the keyboard from the bottom.
    private static native void nativeInsets(
            int top, int right, int bottom, int left, int keyboard);

    private final Activity activity;
    private final InputMethodManager inputMethods;
    private final ClipboardManager clipboard;
    private InputView view;
    private boolean keyboardVisible;

    // The insets last sent to iced.
    private int[] reported;

    public IcedHelper(Activity activity) {
        this.activity = activity;
        this.inputMethods =
                (InputMethodManager) activity.getSystemService(Context.INPUT_METHOD_SERVICE);
        this.clipboard = (ClipboardManager) activity.getSystemService(Context.CLIPBOARD_SERVICE);

        activity.runOnUiThread(this::attach);
    }

    private void attach() {
        view = new InputView(this);
        activity.addContentView(view, new ViewGroup.LayoutParams(1, 1));

        View decor = activity.getWindow().getDecorView();
        decor.setOnApplyWindowInsetsListener(
                (target, insets) -> {
                    reportInsets(insets);
                    onKeyboard(insets);
                    return target.onApplyWindowInsets(insets);
                });

        if (Build.VERSION.SDK_INT >= 30) {
            decor.setWindowInsetsAnimationCallback(new KeyboardAnimation(this));
        }

        decor.requestApplyInsets();

        Context application = activity.getApplicationContext();
        application.registerComponentCallbacks(new TrimMemory(application, activity));
    }

    /**
     * Mirrors the focused iced field.
     *
     * <p>{@code applied} is the number of edits iced has applied; the state
     * is stale while edits sent from here are still in flight. {@code typed}
     * says that keys iced handled changed it.
     */
    public void update(
            boolean enabled,
            int inputType,
            int imeOptions,
            String text,
            int selectionStart,
            int selectionEnd,
            long applied,
            boolean typed) {
        activity.runOnUiThread(
                () -> {
                    if (view != null) {
                        view.update(
                                enabled,
                                inputType,
                                imeOptions,
                                text,
                                selectionStart,
                                selectionEnd,
                                applied,
                                typed);
                    }
                });
    }

    /**
     * Shows dark system bar icons if {@code light}, light ones otherwise.
     *
     * <p>Also colors the bars with the ARGB {@code color}, unless it is 0.
     * Enforced edge-to-edge (API 35 and targetSdk 35) ignores the color.
     */
    @SuppressWarnings("deprecation")
    public void setSystemBars(boolean light, int color) {
        activity.runOnUiThread(
                () -> {
                    Window window = activity.getWindow();

                    if (color != 0) {
                        window.setStatusBarColor(color);
                        window.setNavigationBarColor(color);
                    }

                    if (Build.VERSION.SDK_INT >= 30) {
                        int mask =
                                WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                                        | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;

                        window.getInsetsController().setSystemBarsAppearance(light ? mask : 0, mask);
                    } else {
                        View decor = window.getDecorView();
                        int mask =
                                View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
                                        | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                        int flags = decor.getSystemUiVisibility();

                        decor.setSystemUiVisibility(light ? flags | mask : flags & ~mask);
                    }
                });
    }

    /** Returns the text on the clipboard, or null if it holds none. */
    public String getClipboardText() {
        ClipData clip = clipboard.getPrimaryClip();

        if (clip == null || clip.getItemCount() == 0) {
            return null;
        }

        CharSequence text = clip.getItemAt(0).coerceToText(activity);

        return text == null || text.length() == 0 ? null : text.toString();
    }

    /** Puts the given text on the clipboard. */
    public void setClipboardText(String text) {
        clipboard.setPrimaryClip(ClipData.newPlainText(null, text));
    }

    /**
     * Does what Back does by default: finishes the activity, or moves the
     * task to the back on Android 12+, for a Back press iced didn't use.
     */
    @SuppressWarnings("deprecation")
    public void back() {
        activity.runOnUiThread(activity::onBackPressed);
    }

    /**
     * The font scale of the current configuration at iced's default text
     * size of 16: Android 14+ scales larger text less.
     */
    public float fontScale() {
        DisplayMetrics metrics = activity.getResources().getDisplayMetrics();

        return TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 16, metrics)
                / (16 * metrics.density);
    }

    /**
     * The density of the current configuration, which follows the display
     * size setting.
     */
    public int densityDpi() {
        return activity.getResources().getConfiguration().densityDpi;
    }

    /** Reports the insets to iced when they changed. */
    void reportInsets(WindowInsets insets) {
        int[] next;

        if (Build.VERSION.SDK_INT >= 30) {
            Insets safe =
                    insets.getInsets(
                            WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            Insets keyboard = insets.getInsets(WindowInsets.Type.ime());

            next = new int[] {safe.top, safe.right, safe.bottom, safe.left, keyboard.bottom};
        } else {
            next =
                    new int[] {
                        insets.getSystemWindowInsetTop(),
                        insets.getSystemWindowInsetRight(),
                        insets.getSystemWindowInsetBottom(),
                        insets.getSystemWindowInsetLeft(),
                        0
                    };
        }

        if (!Arrays.equals(next, reported)) {
            reported = next;
            nativeInsets(next[0], next[1], next[2], next[3], next[4]);
        }
    }

    /** Detects the user hiding the keyboard. */
    void onKeyboard(WindowInsets insets) {
        if (Build.VERSION.SDK_INT < 30) {
            return;
        }

        boolean visible = insets.isVisible(WindowInsets.Type.ime());

        // The user hid the keyboard. Without window focus, the app went to
        // the background instead.
        if (keyboardVisible
                && !visible
                && view != null
                && view.hasWindowFocus()
                && view.dismiss()) {
            nativeDismissed();
        }

        keyboardVisible = visible;
    }

    /** Reports the keyboard inset on every frame of its animation. */
    private static final class KeyboardAnimation extends WindowInsetsAnimation.Callback {
        private final IcedHelper helper;

        KeyboardAnimation(IcedHelper helper) {
            super(DISPATCH_MODE_CONTINUE_ON_SUBTREE);
            this.helper = helper;
        }

        @Override
        public WindowInsets onProgress(
                WindowInsets insets, List<WindowInsetsAnimation> animations) {
            helper.reportInsets(insets);
            return insets;
        }
    }

    static int utf8Length(CharSequence text) {
        int length = 0;

        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);

            // A surrogate pair takes 4 bytes, 2 per half.
            length += c < 0x80 ? 1 : c < 0x800 || Character.isSurrogate(c) ? 2 : 3;
        }

        return length;
    }

    /**
     * Forwards memory pressure to the native side: NativeActivity forwards
     * {@code onLowMemory} but not {@code onTrimMemory}.
     */
    private static final class TrimMemory implements ComponentCallbacks2 {
        private final Context application;
        // Weak: the application outlives the activity.
        private final java.lang.ref.WeakReference<Activity> activity;

        TrimMemory(Context application, Activity activity) {
            this.application = application;
            this.activity = new java.lang.ref.WeakReference<>(activity);
        }

        @Override
        public void onTrimMemory(int level) {
            Activity activity = this.activity.get();

            if (activity == null || activity.isDestroyed()) {
                application.unregisterComponentCallbacks(this);
                return;
            }

            // Only while visible: the shell has no surface in the background.
            if (level >= TRIM_MEMORY_RUNNING_LOW && level < TRIM_MEMORY_UI_HIDDEN) {
                activity.onLowMemory();
            }
        }

        @Override
        public void onLowMemory() {}

        @Override
        public void onConfigurationChanged(Configuration configuration) {}
    }

    /**
     * A focusable view over the NativeActivity content that owns the input
     * connection. Its editable mirrors the text around the caret of the
     * focused iced field.
     */
    private static final class InputView extends View {
        private final IcedHelper helper;
        private final Editable editable = Editable.Factory.getInstance().newEditable("");

        private boolean enabled;
        private int inputType;
        private int imeOptions;
        private boolean wantsKeyboard;

        // Edits sent to iced.
        private long sent;

        // Whether the composing text is new text that iced shows as preedit,
        // rather than text of the field that the input method marked.
        private boolean preedit;

        // In UTF-16 units: iced cuts its surrounding text only beyond this.
        private static final int MIN_WINDOW = 128;

        // The last state iced reported.
        private String text = "";
        private int selectionStart;
        private int selectionEnd;

        InputView(IcedHelper helper) {
            super(helper.activity);
            this.helper = helper;

            setFocusable(true);
            setFocusableInTouchMode(true);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return enabled;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
            if (!enabled) {
                return null;
            }

            info.inputType = inputType;
            info.imeOptions = imeOptions;
            info.initialSelStart = Selection.getSelectionStart(editable);
            info.initialSelEnd = Selection.getSelectionEnd(editable);

            if (Build.VERSION.SDK_INT >= 30) {
                info.setInitialSurroundingText(editable);
            }

            return new Connection(this);
        }

        void update(
                boolean enabled,
                int inputType,
                int imeOptions,
                String text,
                int selectionStart,
                int selectionEnd,
                long applied,
                boolean typed) {
            InputMethodManager inputMethods = helper.inputMethods;

            if (!enabled) {
                if (this.enabled) {
                    this.enabled = false;
                    this.wantsKeyboard = false;
                    this.preedit = false;
                    BaseInputConnection.removeComposingSpans(editable);
                    inputMethods.hideSoftInputFromWindow(getWindowToken(), 0);
                    inputMethods.restartInput(this);
                }

                return;
            }

            boolean restart =
                    !this.enabled || this.inputType != inputType || this.imeOptions != imeOptions;

            this.enabled = true;
            this.inputType = inputType;
            this.imeOptions = imeOptions;

            if (text == null) {
                // A field that hides its text, like a password field, shares
                // none: keep the editable empty, so deletions arrive as keys.
                this.text = "";
                this.selectionStart = 0;
                this.selectionEnd = 0;
            } else {
                this.text = text;
                this.selectionStart = selectionStart;
                this.selectionEnd = selectionEnd;
            }

            boolean changed = false;

            // Unless edits are still in flight, take iced's state.
            if (applied >= sent) {
                String committed = committedText();

                if (!matches(committed) && !isShifted(committed)) {
                    // Like a TextView, follow typed keys with the selection
                    // alone: a restart per key thrashes the input method.
                    restart |= !typed && text != null && !text.equals(committed);
                    reset();
                    changed = true;
                }
            }

            if (!hasFocus()) {
                requestFocus();
            }

            if (restart) {
                // The composition belongs to the previous field.
                if (preedit) {
                    preedit = false;
                    BaseInputConnection.removeComposingSpans(editable);
                    sendPreedit("", 0);
                }

                inputMethods.restartInput(this);
            } else if (changed) {
                reportSelection();
            }

            // Below API 30, dismissals go unnoticed: show it on every update.
            if (!wantsKeyboard || Build.VERSION.SDK_INT < 30) {
                wantsKeyboard = true;
                showKeyboard();
            }
        }

        private void showKeyboard() {
            if (Build.VERSION.SDK_INT >= 30) {
                WindowInsetsController controller = getWindowInsetsController();

                if (controller != null) {
                    controller.show(WindowInsets.Type.ime());
                    return;
                }
            }

            // The input method may not serve the view until it has focus.
            post(() -> helper.inputMethods.showSoftInput(this, 0));
        }

        @Override
        public void onWindowFocusChanged(boolean hasWindowFocus) {
            super.onWindowFocusChanged(hasWindowFocus);

            // Back from the background with a focused field.
            if (hasWindowFocus && enabled && wantsKeyboard) {
                showKeyboard();
            }
        }

        /** Forgets the keyboard after the user dismissed it. */
        boolean dismiss() {
            boolean dismissed = enabled && wantsKeyboard;
            wantsKeyboard = false;
            return dismissed;
        }

        /** The editable without the preedit, as iced sees it. */
        private String committedText() {
            int start = BaseInputConnection.getComposingSpanStart(editable);
            int end = BaseInputConnection.getComposingSpanEnd(editable);

            if (!preedit || start < 0) {
                return editable.toString();
            }

            return editable.subSequence(0, start).toString()
                    + editable.subSequence(end, editable.length());
        }

        private boolean matches(String committed) {
            if (!text.equals(committed)) {
                return false;
            }

            int start = Selection.getSelectionStart(editable);
            int end = Selection.getSelectionEnd(editable);

            if (preedit) {
                // iced keeps its caret where the preedit started.
                int composing = BaseInputConnection.getComposingSpanStart(editable);
                return composing == selectionStart && composing == selectionEnd;
            }

            return start == selectionStart && end == selectionEnd;
        }

        /**
         * Whether iced's text is the editable as a window moved along it:
         * the text before and after the selection agrees.
         */
        private boolean isShifted(String committed) {
            if (text.isEmpty()) {
                return false;
            }

            int start = preedit
                    ? BaseInputConnection.getComposingSpanStart(editable)
                    : Selection.getSelectionStart(editable);
            int end = preedit ? start : Selection.getSelectionEnd(editable);

            if (start < 0 || end > committed.length()) {
                return false;
            }

            String before = text.substring(0, selectionStart);
            String after = text.substring(selectionEnd);
            String ownBefore = committed.substring(0, start);
            String ownAfter = committed.substring(end);

            return text.substring(selectionStart, selectionEnd)
                            .equals(committed.substring(start, end))
                    && overlaps(before, ownBefore, true)
                    && overlaps(after, ownAfter, false);
        }

        /**
         * Whether one side of a selection agrees with the other, up to a
         * window edge. Only long sides move, so short ones must be equal.
         */
        private static boolean overlaps(String a, String b, boolean before) {
            if (a.equals(b)) {
                return true;
            }

            if (Math.min(a.length(), b.length()) < MIN_WINDOW) {
                return false;
            }

            return before
                    ? a.endsWith(b) || b.endsWith(a)
                    : a.startsWith(b) || b.startsWith(a);
        }

        /** Replaces the editable with iced's state, dropping any composition. */
        private void reset() {
            if (preedit) {
                preedit = false;
                sendPreedit("", 0);
            }

            BaseInputConnection.removeComposingSpans(editable);
            editable.replace(0, editable.length(), text);
            Selection.setSelection(editable, selectionStart, selectionEnd);
        }

        private void reportSelection() {
            helper.inputMethods.updateSelection(
                    this,
                    Selection.getSelectionStart(editable),
                    Selection.getSelectionEnd(editable),
                    BaseInputConnection.getComposingSpanStart(editable),
                    BaseInputConnection.getComposingSpanEnd(editable));
        }

        /**
         * Sends iced the replacement of the given range of the editable with
         * the given text. The selected text is replaced too.
         */
        private void replace(int start, int end, CharSequence text) {
            int selectionStart = Selection.getSelectionStart(editable);
            int selectionEnd = Selection.getSelectionEnd(editable);

            // iced only edits around its selection: widen the range to cover
            // it, and send the text in between again.
            int from = Math.min(start, selectionStart);
            int to = Math.max(end, selectionEnd);
            String replacement =
                    editable.subSequence(from, start).toString()
                            + text
                            + editable.subSequence(end, to);

            sendReplace(
                    utf8Length(editable.subSequence(from, selectionStart)),
                    utf8Length(editable.subSequence(selectionEnd, to)),
                    replacement);
        }

        /**
         * Sends iced an edit: delete {@code before} and {@code after} bytes
         * around its selection, then replace the selection with {@code text},
         * unless it is null.
         */
        void sendReplace(int before, int after, String text) {
            nativeReplace(before, after, text);
            sent++;
        }

        private void deleteSelection() {
            if (Selection.getSelectionStart(editable) != Selection.getSelectionEnd(editable)) {
                sendReplace(0, 0, "");
            }
        }

        private void sendPreedit(CharSequence text, int caret) {
            String content = text.toString();
            int offset =
                    utf8Length(content.substring(0, Math.max(0, Math.min(caret, content.length()))));

            nativePreedit(content, offset, offset);
            sent++;
        }

        private boolean sendKey(int keyCode) {
            if (!nativeKey(keyCode)) {
                return false;
            }

            sent++;
            return true;
        }

        /** Turns a preedit into text of the field. */
        private void commitPreedit() {
            if (!preedit) {
                return;
            }

            int start = BaseInputConnection.getComposingSpanStart(editable);
            int end = BaseInputConnection.getComposingSpanEnd(editable);

            preedit = false;

            if (start >= 0) {
                // iced's caret sits at the preedit.
                sendReplace(0, 0, editable.subSequence(start, end).toString());
            }
        }
    }

    /** Forwards the edits of the input method to iced. */
    private static final class Connection extends BaseInputConnection {
        private final InputView view;
        private int batch;

        Connection(InputView view) {
            super(view, true);
            this.view = view;
        }

        @Override
        public Editable getEditable() {
            return view.editable;
        }

        @Override
        public boolean beginBatchEdit() {
            batch++;
            return true;
        }

        @Override
        public boolean endBatchEdit() {
            if (batch > 0 && --batch == 0) {
                view.reportSelection();
            }

            return batch > 0;
        }

        private boolean done() {
            if (batch == 0) {
                view.reportSelection();
            }

            return true;
        }

        @Override
        public boolean commitText(CharSequence text, int newCursorPosition) {
            int start = getComposingSpanStart(view.editable);

            if (view.preedit) {
                // iced's caret sits at the preedit, which the text replaces.
                view.preedit = false;
                view.sendReplace(0, 0, text.toString());
            } else if (start >= 0) {
                view.replace(start, getComposingSpanEnd(view.editable), text);
            } else {
                view.replace(
                        Selection.getSelectionStart(view.editable),
                        Selection.getSelectionEnd(view.editable),
                        text);
            }

            super.commitText(text, newCursorPosition);
            return done();
        }

        @Override
        public boolean setComposingText(CharSequence text, int newCursorPosition) {
            int start = getComposingSpanStart(view.editable);

            if (start >= 0 && !view.preedit) {
                // The input method edits text of the field: keep it there.
                view.replace(start, getComposingSpanEnd(view.editable), text);
            } else {
                if (!view.preedit) {
                    // Typing over a selection deletes it.
                    view.deleteSelection();
                }

                view.preedit = true;
                view.sendPreedit(
                        text, newCursorPosition > 0 ? text.length() + newCursorPosition - 1 : 0);
            }

            super.setComposingText(text, newCursorPosition);
            return done();
        }

        @Override
        public boolean setComposingRegion(int start, int end) {
            view.commitPreedit();
            super.setComposingRegion(start, end);
            return done();
        }

        @Override
        public boolean finishComposingText() {
            view.commitPreedit();
            super.finishComposingText();
            return done();
        }

        @Override
        public boolean deleteSurroundingText(int beforeLength, int afterLength) {
            view.commitPreedit();

            Editable editable = view.editable;
            int start = Selection.getSelectionStart(editable);
            int end = Selection.getSelectionEnd(editable);
            int from = Math.max(0, start - beforeLength);
            int to = Math.min(editable.length(), end + afterLength);

            deleteAround(editable, from, start, end, to);

            super.deleteSurroundingText(beforeLength, afterLength);
            return done();
        }

        @Override
        public boolean deleteSurroundingTextInCodePoints(int beforeLength, int afterLength) {
            view.commitPreedit();

            Editable editable = view.editable;
            int start = Selection.getSelectionStart(editable);
            int end = Selection.getSelectionEnd(editable);
            int from = start;
            int to = end;

            for (int i = 0; i < beforeLength && from > 0; i++) {
                from = Character.offsetByCodePoints(editable, from, -1);
            }

            for (int i = 0; i < afterLength && to < editable.length(); i++) {
                to = Character.offsetByCodePoints(editable, to, 1);
            }

            deleteAround(editable, from, start, end, to);

            super.deleteSurroundingTextInCodePoints(beforeLength, afterLength);
            return done();
        }

        /** Deletes [from, start) and [end, to), keeping the selection. */
        private void deleteAround(
                Editable editable, int from, int start, int end, int to) {
            if (from == start && end == to) {
                return;
            }

            view.sendReplace(
                    utf8Length(editable.subSequence(from, start)),
                    utf8Length(editable.subSequence(end, to)),
                    null);
        }

        @Override
        public boolean setSelection(int start, int end) {
            // iced has no way to move its selection from here: report the
            // current one back.
            view.commitPreedit();
            return done();
        }

        @Override
        public boolean performEditorAction(int action) {
            view.commitPreedit();
            view.sendKey(KeyEvent.KEYCODE_ENTER);
            return true;
        }

        @Override
        public boolean sendKeyEvent(KeyEvent event) {
            if (event.getAction() != KeyEvent.ACTION_DOWN) {
                return true;
            }

            view.commitPreedit();

            if (!view.sendKey(event.getKeyCode())) {
                int character = event.getUnicodeChar();

                if (character != 0) {
                    commitText(new String(Character.toChars(character)), 1);
                }
            }

            return true;
        }

        @Override
        public void closeConnection() {
            view.commitPreedit();
            super.closeConnection();
        }
    }
}
