package eu.desalvo.multibackup.mobile;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.CookieManager;
import android.webkit.SslErrorHandler;
import android.net.http.SslError;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.net.URI;
import java.net.URISyntaxException;
import java.util.Locale;

/** Native HTTPS-only remote server console; no backup data or age keys on device. */
public final class MainActivity extends Activity {
    private static final String PREFS = "multi_backup_mobile";
    private static final String SERVER = "server_origin";
    private WebView webView;
    private String origin;

    private static String normalizeOrigin(String entered) throws URISyntaxException {
        URI input = new URI(entered.trim());
        if (!"https".equalsIgnoreCase(input.getScheme()) ||
                input.getHost() == null || input.getHost().isEmpty() ||
                input.getRawUserInfo() != null || input.getRawQuery() != null ||
                input.getRawFragment() != null ||
                !(input.getRawPath() == null || input.getRawPath().isEmpty() || "/".equals(input.getRawPath())) ||
                input.getPort() == 0 || input.getPort() > 65535) {
            throw new URISyntaxException(entered, "Enter a server HTTPS origin only");
        }
        return new URI("https", null, input.getHost().toLowerCase(Locale.ROOT),
                input.getPort() == 443 ? -1 : input.getPort(), null, null, null).toString();
    }

    private static String requestOrigin(Uri url) throws URISyntaxException {
        URI target = new URI(url.toString());
        if (!"https".equalsIgnoreCase(target.getScheme()) || target.getHost() == null ||
                target.getRawUserInfo() != null || target.getPort() == 0 || target.getPort() > 65535) {
            throw new URISyntaxException("", "Invalid HTTPS request");
        }
        return normalizeOrigin(new URI("https", null, target.getHost(), target.getPort(),
                null, null, null).toString());
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        origin = getSharedPreferences(PREFS, MODE_PRIVATE).getString(SERVER, "");
        try {
            origin = normalizeOrigin(origin);
            showConsole();
        } catch (URISyntaxException invalid) {
            showSetup();
        }
    }

    private LinearLayout container() {
        LinearLayout layout = new LinearLayout(this);
        layout.setOrientation(LinearLayout.VERTICAL);
        layout.setBackgroundColor(Color.rgb(8, 23, 49));
        layout.setOnApplyWindowInsetsListener((view, insets) -> {
            view.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                    insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            return insets;
        });
        setContentView(layout);
        return layout;
    }

    private void showSetup() {
        LinearLayout layout = container();
        new Welcome(this, getSharedPreferences(PREFS, MODE_PRIVATE)).show(layout, input -> {
            try {
                origin = normalizeOrigin(input);
            } catch (URISyntaxException invalid) {
                return false;
            }
            getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString(SERVER, origin).apply();
            showConsole();
            return true;
        });
    }

    private void showConsole() {
        final String serverOrigin = origin;
        LinearLayout layout = container();
        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(android.view.Gravity.CENTER_VERTICAL);
        int inset = Math.round(16 * getResources().getDisplayMetrics().density);
        bar.setPadding(inset, 0, inset, 0);
        TextView title = new TextView(this);
        title.setText("Multi Backup · Remoto");
        title.setTextColor(Color.WHITE);
        title.setTextSize(17);
        bar.addView(title, new LinearLayout.LayoutParams(0,
                ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        Button change = new Button(this);
        change.setText("Server");
        change.setOnClickListener(view -> {
            change.setEnabled(false);
            if (webView != null) {
                webView.stopLoading();
                webView.clearCache(true);
                layout.removeView(webView);
                webView.destroy();
                webView = null;
            }
            android.webkit.WebStorage.getInstance().deleteAllData();
            origin = "";
            getSharedPreferences(PREFS, MODE_PRIVATE).edit().remove(SERVER).apply();
            CookieManager.getInstance().removeAllCookies(removed -> {
                CookieManager.getInstance().flush();
                if (!isFinishing() && !isDestroyed()) showSetup();
            });
        });
        bar.addView(change);
        layout.addView(bar);

        webView = new WebView(this);
        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        settings.setSafeBrowsingEnabled(true);
        webView.setWebChromeClient(new WebChromeClient());
        WebView.setWebContentsDebuggingEnabled(false);
        CookieManager.getInstance().setAcceptCookie(true);
        CookieManager.getInstance().setAcceptThirdPartyCookies(webView, false);
        webView.setWebViewClient(new WebViewClient() {
            // Navigation callbacks alone do not cover form POSTs. Keep the
            // server CSP in force for redirects and browser-managed requests.
            @Override public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                try {
                    if (serverOrigin.equals(requestOrigin(request.getUrl()))) return null;
                } catch (URISyntaxException ignored) { /* reject below */ }
                return new WebResourceResponse("text/plain", "UTF-8", 403, "Blocked",
                        java.util.Collections.emptyMap(), new java.io.ByteArrayInputStream(new byte[0]));
            }
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                Uri url = request.getUrl();
                if ("https".equalsIgnoreCase(url.getScheme())) {
                    try {
                        if (serverOrigin.equals(requestOrigin(url))) return false;
                    } catch (URISyntaxException ignored) { return true; }
                    // Deliberate external links leave the authenticated WebView.
                    if (request.isForMainFrame() && request.hasGesture() && !request.isRedirect()) {
                        Intent intent = new Intent(Intent.ACTION_VIEW, url);
                        if (intent.resolveActivity(getPackageManager()) != null) startActivity(intent);
                    }
                }
                return true;
            }
            @Override public void onReceivedSslError(WebView view, SslErrorHandler handler, SslError error) {
                handler.cancel(); // No self-signed TLS bypass on mobile.
            }
        });
        layout.addView(webView, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
        webView.loadUrl(serverOrigin + "/");
    }

    @Override public void onBackPressed() {
        if (webView != null && webView.canGoBack()) webView.goBack();
        else super.onBackPressed();
    }

    @Override protected void onDestroy() {
        if (webView != null) { webView.destroy(); webView = null; }
        super.onDestroy();
    }
}
