package eu.desalvo.multibackup.mobile;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.SharedPreferences;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.*;

import static android.view.ViewGroup.LayoutParams.MATCH_PARENT;
import static android.view.ViewGroup.LayoutParams.WRAP_CONTENT;

/** An offline start screen. Only MainActivity may validate and persist the HTTPS origin. */
final class Welcome {
    interface Connect { boolean submit(String input); }
    private static final int PAPER = 0xfff7fafd, INK = 0xff0c243b, MUTED = 0xff4c6375;
    private static final int WHITE = 0xffffffff, BLUE = 0xff05528c, DARK = 0xff031323;
    private static final String LANGUAGE = "welcomeLanguage";
    private final Activity host;
    private final SharedPreferences prefs;
    private boolean it;
    private String preference;
    private EditText address;

    Welcome(Activity host, SharedPreferences prefs) {
        this.host = host;
        this.prefs = prefs;
        preference = prefs.getString(LANGUAGE, "auto");
    }

    private int dp(int n) { return Math.round(n * host.getResources().getDisplayMetrics().density); }
    private String tr(String italian, String english) { return it ? italian : english; }

    private GradientDrawable box(int color, int radius) {
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(color);
        bg.setCornerRadius(dp(radius));
        return bg;
    }
    private LinearLayout group(int direction) {
        LinearLayout view = new LinearLayout(host);
        view.setOrientation(direction);
        view.setGravity(Gravity.CENTER_VERTICAL);
        return view;
    }
    private TextView text(String value, int size, int color, boolean bold) {
        TextView t = new TextView(host);
        t.setText(value);
        t.setTextColor(color);
        t.setTextSize(size);
        t.setIncludeFontPadding(false);
        if (bold) t.setTypeface(Typeface.DEFAULT_BOLD);
        return t;
    }
    private void button(LinearLayout view, String label, View.OnClickListener action) {
        view.setContentDescription(label);
        view.setFocusable(true);
        view.setOnClickListener(action);
        view.setForeground(new android.graphics.drawable.RippleDrawable(
                android.content.res.ColorStateList.valueOf(0x243b91be), null, box(WHITE, 14)));
        view.setAccessibilityDelegate(new View.AccessibilityDelegate() {
            @Override public void onInitializeAccessibilityNodeInfo(View v, android.view.accessibility.AccessibilityNodeInfo info) {
                super.onInitializeAccessibilityNodeInfo(v, info);
                info.setClassName(Button.class.getName());
            }
        });
    }
    private LinearLayout.LayoutParams flexible() {
        return new LinearLayout.LayoutParams(0, WRAP_CONTENT, 1);
    }
    private void photo(FrameLayout parent, int height) {
        ImageView image = new ImageView(host);
        image.setImageResource(R.drawable.welcome);
        image.setScaleType(ImageView.ScaleType.CENTER_CROP);
        image.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        image.setForeground(new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
                new int[]{0xaa001222, 0x00001020, 0x00001020}));
        parent.addView(image, MATCH_PARENT, height);
    }

    void show(LinearLayout root, Connect connect) {
        String draft = address == null ? "" : address.getText().toString();
        it = preference.equals("it") || (preference.equals("auto") &&
                host.getResources().getConfiguration().getLocales().get(0).getLanguage().equals("it"));
        android.content.res.Configuration config = host.getResources().getConfiguration();
        boolean wide = config.screenWidthDp >= 700 && config.fontScale < 1.5f;
        int hero = dp(Math.min(420, Math.max(180, Math.round(config.screenHeightDp * 0.39f))));
        int margin = dp(wide ? 44 : 22);
        root.removeAllViews();
        FrameLayout screen = new FrameLayout(host);
        screen.setBackgroundColor(wide ? DARK : PAPER);
        root.addView(screen, MATCH_PARENT, MATCH_PARENT);
        if (wide) photo(screen, MATCH_PARENT);
        ScrollView scroll = new ScrollView(host);
        scroll.setFillViewport(true);
        screen.addView(scroll, MATCH_PARENT, MATCH_PARENT);
        FrameLayout body = new FrameLayout(host);
        scroll.addView(body, MATCH_PARENT, WRAP_CONTENT);
        if (!wide) photo(body, hero);
        LinearLayout content = group(LinearLayout.VERTICAL);
        content.setGravity(Gravity.TOP | Gravity.END);
        body.addView(content, MATCH_PARENT, wide ? MATCH_PARENT : WRAP_CONTENT);
        LinearLayout top = group(LinearLayout.HORIZONTAL);
        top.setPadding(margin, dp(14), margin, 0);
        top.addView(new Symbol(Icon.CLOUD, 0xff57e6ff), dp(35), dp(35));
        TextView brand = text("Multi Backup", 22, WHITE, true);
        brand.setPadding(dp(10), 0, dp(5), 0);
        brand.setLetterSpacing(-0.025f);
        brand.setAutoSizeTextTypeUniformWithConfiguration(14, 23, 1, android.util.TypedValue.COMPLEX_UNIT_SP);
        brand.setMaxLines(1);
        top.addView(brand, new LinearLayout.LayoutParams(0, dp(48), 1));
        brand.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout lang = group(LinearLayout.HORIZONTAL);
        GradientDrawable pill = box(0x8011212f, 30);
        pill.setStroke(dp(1), 0x65ffffff);
        lang.setBackground(pill);
        lang.setPadding(dp(14), 0, dp(14), 0);
        lang.setMinimumHeight(dp(48));
        lang.addView(new Symbol(Icon.GLOBE, WHITE), dp(17), dp(17));
        lang.addView(text(it ? "  IT" : "  EN", 14, WHITE, true));
        String title = tr("Lingua della schermata iniziale", "Welcome screen language");
        button(lang, title + (it ? ", Italiano" : ", English"), v -> {
            String[] options = {"auto", "it", "en"};
            new AlertDialog.Builder(host).setTitle(title).setSingleChoiceItems(
                    new String[]{tr("Automatica", "Automatic"), "Italiano", "English"},
                    java.util.Arrays.asList(options).indexOf(preference), (dialog, index) -> {
                        dialog.dismiss();
                        preference = options[index];
                        prefs.edit().putString(LANGUAGE, preference).apply();
                        show(root, connect);
                    }).show();
        });
        top.addView(lang, WRAP_CONTENT, WRAP_CONTENT);
        content.addView(top, MATCH_PARENT, WRAP_CONTENT);
        if (wide) content.addView(new View(host), new LinearLayout.LayoutParams(1, dp(18), 1));
        LinearLayout panel = group(LinearLayout.VERTICAL);
        panel.setBackground(box(PAPER, 28));
        panel.setPadding(dp(24), dp(26), dp(24), dp(12));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                wide ? dp(Math.min(460, Math.round(config.screenWidthDp * 0.56f))) : MATCH_PARENT, WRAP_CONTENT);
        lp.setMargins(0, wide ? 0 : hero - dp(90), wide ? margin : 0, wide ? dp(28) : 0);
        content.addView(panel, lp);
        if (wide) content.addView(new View(host), new LinearLayout.LayoutParams(1, 0, 1));
        TextView heading = text(tr("Collegati al server", "Connect to server"), 32, INK, true);
        heading.setLetterSpacing(-0.035f);
        if (Build.VERSION.SDK_INT >= 28) heading.setAccessibilityHeading(true);
        panel.addView(heading);
        form(panel, draft, connect);
        panel.addView(entry(true), MATCH_PARENT, WRAP_CONTENT);
        View rule = new View(host);
        rule.setBackgroundColor(0xffdae4ec);
        panel.addView(rule, MATCH_PARENT, dp(1));
        panel.addView(entry(false), MATCH_PARENT, WRAP_CONTENT);
        screen.setFocusableInTouchMode(true);
        screen.requestFocus();
    }

    private void form(LinearLayout panel, String draft, Connect connect) {
        TextView label = text(tr("Indirizzo del server", "Server address"), 14, MUTED, true);
        label.setPadding(0, dp(24), 0, dp(8));
        panel.addView(label);
        LinearLayout field = group(LinearLayout.HORIZONTAL);
        field.setPadding(dp(15), 0, dp(12), 0);
        GradientDrawable border = box(WHITE, 14);
        border.setStroke(dp(1), 0xffafbfcd);
        field.setBackground(border);
        field.addView(new Symbol(Icon.GLOBE, MUTED), dp(20), dp(20));
        address = new EditText(host);
        address.setId(View.generateViewId());
        label.setLabelFor(address.getId());
        address.setSingleLine(true);
        address.setSaveEnabled(false);
        address.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        address.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        address.setImeOptions(EditorInfo.IME_ACTION_GO);
        address.setBackground(null);
        address.setPadding(dp(10), dp(10), 0, dp(10));
        address.setMinHeight(dp(54));
        address.setTextColor(INK);
        address.setTextSize(16);
        address.setHintTextColor(MUTED);
        address.setHint("https://backup.example.org");
        address.setText(draft);
        address.setSelection(draft.length());
        address.setOnFocusChangeListener((v, active) ->
                border.setStroke(dp(active ? 2 : 1), active ? BLUE : 0xffafbfcd));
        field.addView(address, flexible());
        panel.addView(field, MATCH_PARENT, WRAP_CONTENT);
        TextView error = text(tr("Usa https://nome-server e, se serve, la porta. Rimuovi percorsi e credenziali.",
                "Use https://server-name and an optional port. Remove paths and credentials."), 14, 0xffa61e14, false);
        error.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        error.setPadding(0, dp(8), 0, 0);
        error.setVisibility(View.GONE);
        panel.addView(error);
        LinearLayout submit = group(LinearLayout.HORIZONTAL);
        submit.setGravity(Gravity.CENTER);
        submit.setMinimumHeight(dp(54));
        submit.setBackground(box(BLUE, 14));
        String caption = tr("Connetti", "Connect");
        TextView action = text(caption, 17, WHITE, true);
        action.setPadding(0, dp(8), dp(12), dp(8));
        submit.addView(action, WRAP_CONTENT, WRAP_CONTENT);
        submit.addView(new Symbol(Icon.ARROW, WHITE), dp(22), dp(22));
        button(submit, caption, v -> {
            if (address.getText().toString().trim().isEmpty()) return;
            android.os.IBinder token = address.getWindowToken();
            if (connect.submit(address.getText().toString())) {
                host.getSystemService(InputMethodManager.class).hideSoftInputFromWindow(token, 0);
            } else {
                error.setVisibility(View.VISIBLE);
                address.requestFocus();
                border.setStroke(dp(2), 0xffa61e14);
            }
        });
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT);
        lp.setMargins(0, dp(14), 0, dp(15));
        panel.addView(submit, lp);
        submit.setEnabled(!draft.trim().isEmpty());
        submit.setAlpha(submit.isEnabled() ? 1f : 0.81f);
        address.addTextChangedListener(new TextWatcher() {
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            public void onTextChanged(CharSequence s, int start, int before, int count) {}
            public void afterTextChanged(Editable value) {
                error.setVisibility(View.GONE);
                border.setStroke(dp(2), BLUE);
                submit.setEnabled(!value.toString().trim().isEmpty());
                submit.setAlpha(submit.isEnabled() ? 1f : 0.81f);
            }
        });
        address.setOnEditorActionListener((view, id, key) -> {
            if (id != EditorInfo.IME_ACTION_GO) return false;
            if (submit.isEnabled()) submit.performClick();
            return true;
        });
    }

    private LinearLayout entry(boolean guide) {
        String title = guide ? tr("Guida rapida", "Quick guide") : tr("Informazioni", "About Multi Backup");
        String detail = guide ? tr("Indirizzo, rete e certificato", "Address, network and certificate")
                : tr("Versione e dati sul dispositivo", "Version and data on this device");
        LinearLayout row = group(LinearLayout.HORIZONTAL);
        row.setPadding(0, dp(16), 0, dp(16));
        FrameLayout tile = new FrameLayout(host);
        tile.setBackground(box(guide ? 0xffdfedf7 : 0xffd7f0ed, 13));
        tile.addView(new Symbol(guide ? Icon.BOOK : Icon.INFO, guide ? BLUE : 0xff096552),
                new FrameLayout.LayoutParams(dp(23), dp(23), Gravity.CENTER));
        row.addView(tile, dp(44), dp(44));
        LinearLayout copy = group(LinearLayout.VERTICAL);
        copy.setPadding(dp(14), 0, dp(12), 0);
        copy.addView(text(title, 17, INK, true));
        TextView subtitle = text(detail, 14, MUTED, false);
        subtitle.setPadding(0, dp(3), 0, 0);
        copy.addView(subtitle);
        row.addView(copy, flexible());
        row.addView(new Symbol(Icon.NEXT, MUTED), dp(17), dp(17));
        button(row, title + ". " + detail, v -> new AlertDialog.Builder(host).setTitle(title)
                .setMessage(guide ? guideText() : aboutText())
                .setPositiveButton(tr("Fine", "Done"), null).show());
        return row;
    }

    private String guideText() {
        return tr("Chiedi l’indirizzo HTTPS all’amministratore. Inserisci solo il nome del server con il prefisso https:// e l’eventuale porta.",
                  "Ask your administrator for the HTTPS address. Enter only the https:// prefix, server name and optional port.")
                + "\n\nhttps://backup.example.org:8443\n\n"
                + tr("Per un server privato collegati alla sua rete o alla VPN. Se il certificato non è valido contatta l’amministratore.",
                     "For a private server, join its network or VPN. Contact your administrator if the certificate is invalid.")
                + "\n\n" + tr("Accedi nella console. Per cambiare server esci dall’account e tocca Server.",
                     "Sign in on the console. To switch servers, sign out and tap Server.");
    }

    private String aboutText() {
        String version = "Multi Backup";
        try {
            PackageInfo app = host.getPackageManager().getPackageInfo(host.getPackageName(), 0);
            version += " " + app.versionName + " · Build " + app.versionCode;
        } catch (PackageManager.NameNotFoundException ignored) { /* No fabricated version. */ }
        return version + "\n\n" + tr("La console gestisce i backup sul server. Non esegue il backup del dispositivo.",
                "This console manages server backups. It does not back up this device.")
                + "\n\n" + tr("L’app ricorda il server e la lingua. La sessione WebView può restare attiva. Le chiavi dei backup restano sul server.",
                "The app remembers your server and language. The WebView session may persist. Backup keys stay on the server.");
    }

    private enum Icon { CLOUD, GLOBE, BOOK, INFO, NEXT, ARROW }
    private final class Symbol extends View {
        private final Paint stroke = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Path path = new Path();
        Symbol(Icon icon, int color) {
            super(host);
            setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            stroke.setStyle(Paint.Style.STROKE);
            stroke.setStrokeWidth(1.9f);
            stroke.setStrokeCap(Paint.Cap.ROUND);
            stroke.setStrokeJoin(Paint.Join.ROUND);
            stroke.setColor(color);
            switch (icon) {
                case CLOUD:
                    path.moveTo(8,19);
                    path.cubicTo(0,19,0,10,6,9);
                    path.cubicTo(7,1,18,2,19,10);
                    path.cubicTo(24,11,24,19,16,19);
                    path.moveTo(12,21); path.lineTo(12,11);
                    path.moveTo(8.5f,14.5f); path.lineTo(12,11); path.lineTo(15.5f,14.5f);
                    break;
                case GLOBE:
                    path.addCircle(12,12,10,Path.Direction.CW);
                    path.addOval(8,2,16,22,Path.Direction.CW);
                    path.moveTo(2,12); path.lineTo(22,12);
                    break;
                case BOOK:
                    path.moveTo(12,6); path.lineTo(9,4.5f); path.lineTo(2,4.5f);
                    path.lineTo(2,18); path.lineTo(9,18); path.lineTo(12,20);
                    path.lineTo(15,18); path.lineTo(22,18); path.lineTo(22,4.5f);
                    path.lineTo(15,4.5f); path.lineTo(12,6); path.lineTo(12,20);
                    break;
                case INFO:
                    path.addCircle(12,12,10,Path.Direction.CW);
                    path.moveTo(12,7); path.lineTo(12,7.3f);
                    path.moveTo(11,11); path.lineTo(12,11); path.lineTo(12,17);
                    break;
                case NEXT:
                    path.moveTo(9,5); path.lineTo(16,12); path.lineTo(9,19);
                    break;
                case ARROW:
                    path.moveTo(3,12); path.lineTo(20,12);
                    path.moveTo(14,6); path.lineTo(20,12); path.lineTo(14,18);
                    break;
            }
        }
        @Override protected void onDraw(Canvas canvas) {
            canvas.save();
            canvas.scale(getWidth() / 24f, getHeight() / 24f);
            canvas.drawPath(path, stroke);
            canvas.restore();
        }
    }
}
