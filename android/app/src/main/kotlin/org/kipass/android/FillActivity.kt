package org.kipass.android

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.service.autofill.Dataset
import android.view.autofill.AutofillId
import android.view.autofill.AutofillManager
import android.view.autofill.AutofillValue
import android.widget.RemoteViews
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import java.security.MessageDigest

fun Context.appLabel(app: String): String =
    runCatching { packageManager.getApplicationLabel(packageManager.getApplicationInfo(app, 0)).toString() }.getOrDefault(app)

/** Opened by a tap on the KiPass line in another app: unlock, choose the entry, fill it in. */
class FillActivity : ComponentActivity() {
    override fun onUserInteraction() = model.onTouched()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        protectScreen()
        val app = intent.getStringExtra("app") ?: return finish()
        val form = Form(app, intent.getStringExtra("site"), intent.getBooleanExtra("insecure", false), id("user"), id("password"))
        val target = if (form.site != null) "site:${form.site}" else signature(app)?.let { "app:$app:$it" }
        if (savedInstanceState == null) model.goHome()
        setContent {
            KiPassTheme {
                Surface(color = MaterialTheme.colorScheme.surfaceContainer) {
                    val root = model.root
                    if (root == null) LockedScreen(model) else Choose(root, form, target)
                }
            }
        }
    }

    @Composable
    private fun Choose(root: Group, form: Form, target: String?) {
        val linked = remember(root) { target?.let(model.links::entries).orEmpty() }
        // All open databases are searched; [owner] tells which one an entry is from.
        val owner = remember(model.openDbs.map { it.root }) { model.openDbs.flatMap { db -> db.root!!.allEntries().map { it to db } }.toMap() }
        val fitting = remember(owner) {
            owner.keys.filter { it.id in linked || if (form.site == null) fitsApp(it.url, form.app) else fitsSite(it.url, form.site) }
        }
        // Without a question only for exactly this site, or after the user agreed once. A subdomain
        // can belong to somebody else, and an app with the right name can be a fake.
        fun sure(e: Entry) = form.trusted && (e.id in linked || (form.site != null && e in fitting && hostOf(e.url) == form.site))
        if (fitting.size == 1 && sure(fitting[0])) {
            LaunchedEffect(Unit) { fill(form, fitting[0], owner[fitting[0]]) }
            return
        }
        val name = appLabel(form.app)
        val place = if (form.site == null) name else if (form.isBrowser) (if (form.insecure) "http://" else "") + form.site else "${form.site} ($name)"
        var asked by remember { mutableStateOf<Entry?>(null) }
        ListScreen(model, root, Picker(place, fitting) { if (sure(it)) fill(form, it, owner[it]) else asked = it })
        asked?.let { e ->
            AlertDialog(
                { asked = null },
                { TextButton({ if (target != null) model.links.add(target, e.id); fill(form, e, owner[e]) }) { Text(stringResource(R.string.fill)) } },
                dismissButton = { TextButton({ asked = null }) { Text(stringResource(R.string.cancel)) } },
                title = { Text(stringResource(R.string.fill_question, e.title.ifEmpty { stringResource(R.string.no_title) })) },
                text = { Text(stringResource(R.string.fill_warning, place, hostOf(e.url) ?: stringResource(R.string.fill_no_address))) },
            )
        }
    }

    @Suppress("DEPRECATION") // The newer builders need Android 13.
    private fun fill(form: Form, entry: Entry, from: Db?) {
        from?.let(model::select)
        val dataset = Dataset.Builder(RemoteViews(packageName, R.layout.autofill_line))
        val password = Native.value(entry.id, "Password").orEmpty()
        form.user?.let { dataset.setValue(it, AutofillValue.forText(entry.user)) }
        form.password?.let { dataset.setValue(it, AutofillValue.forText(password)) }
        val result = Intent().putExtra(AutofillManager.EXTRA_AUTHENTICATION_RESULT, dataset.build())
        // The system must forget the values after filling.
        if (Build.VERSION.SDK_INT >= 31) result.putExtra(AutofillManager.EXTRA_AUTHENTICATION_RESULT_EPHEMERAL_DATASET, true)
        setResult(RESULT_OK, result)
        finish()
    }

    @Suppress("DEPRECATION")
    private fun id(name: String): AutofillId? = intent.getParcelableExtra(name)

    /** An app is remembered together with its signature: another app can take the same name. */
    @Suppress("DEPRECATION")
    private fun signature(app: String): String? = runCatching {
        val signers = if (Build.VERSION.SDK_INT >= 28) packageManager.getPackageInfo(app, PackageManager.GET_SIGNING_CERTIFICATES).signingInfo!!.apkContentsSigners
        else packageManager.getPackageInfo(app, PackageManager.GET_SIGNATURES).signatures!!
        val hashes = signers.map { s -> MessageDigest.getInstance("SHA-256").digest(s.toByteArray()).joinToString("") { "%02x".format(it) } }
        hashes.sorted().joinToString("+")
    }.getOrNull()
}
