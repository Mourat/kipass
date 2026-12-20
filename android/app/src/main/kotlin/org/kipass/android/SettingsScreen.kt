package org.kipass.android

import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.material3.OutlinedTextField
import androidx.compose.foundation.text.KeyboardOptions
import android.content.ActivityNotFoundException
import android.content.Intent
import android.os.Build
import android.provider.Settings.ACTION_REQUEST_SET_AUTOFILL_SERVICE
import android.view.autofill.AutofillManager
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle

private const val CHROME = "com.android.chrome"
private val MINUTES = listOf(60 to R.string.after_1_minute, 300 to R.string.after_5_minutes, 900 to R.string.after_15_minutes)
private val DELAYS = listOf(0 to R.string.at_once) + MINUTES
private val THEMES = listOf(0 to R.string.theme_system, 1 to R.string.theme_light, 2 to R.string.theme_dark)
private val IDLE = MINUTES + (0 to R.string.never)

@Composable
fun SettingsScreen(model: AppModel) {
    val activity = LocalActivity.current ?: return
    val settings = model.settings
    var newPin by remember { mutableStateOf(false) }
    if (newPin) {
        BackHandler { newPin = false }
        NewPinScreen(model, R.string.cancel, onDismiss = { newPin = false }, onDone = { newPin = false })
        return
    }
    BackHandler { model.settingsOpen = false }
    var askTheme by remember { mutableStateOf(false) }
    var askDelay by remember { mutableStateOf(false) }
    var askIdle by remember { mutableStateOf(false) }
    var changingKey by remember { mutableStateOf(false) }
    var removePin by remember { mutableStateOf(false) }

    // Looked at again after a visit to the system settings.
    var fillsIn by remember { mutableStateOf(false) }
    var fingerprint by remember { mutableStateOf(false) }
    val autofill = remember { activity.getSystemService(AutofillManager::class.java) }
    val hasChrome = remember { activity.packageManager.getLaunchIntentForPackage(CHROME) != null }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(Unit) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            fillsIn = autofill?.hasEnabledAutofillServices() == true
            fingerprint = model.unlocker.fingerprintPossible(activity)
        }
    }

    Column(Modifier.fillMaxSize().safeDrawingPadding()) {
        Row(Modifier.padding(4.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton({ model.settingsOpen = false }) { Icon(painterResource(R.drawable.arrow_back), stringResource(R.string.back)) }
            Text(stringResource(R.string.settings), Modifier.padding(start = 4.dp), style = MaterialTheme.typography.titleLarge)
        }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, bottom = 24.dp)) {
            Part(
                R.string.appearance,
                listOf { Option(R.drawable.contrast, stringResource(R.string.theme), THEMES.find { it.first == settings.theme }?.let { stringResource(it.second) }, { askTheme = true }) },
            )
            Part(
                R.string.unlocking,
                buildList {
                    add { Option(R.drawable.pin, stringResource(R.string.pin), stringResource(if (model.pinSet) R.string.pin_on else R.string.pin_off), { newPin = true }) {
                        if (model.pinSet) TextButton({ removePin = true }) { Text(stringResource(R.string.remove)) }
                    } }
                    if (Build.VERSION.SDK_INT >= 30 && model.pinSet && fingerprint) add {
                        Toggle(R.drawable.fingerprint, R.string.fingerprint, null, model.fingerprintSet) {
                            if (it) askFingerprint(activity, model.unlocker.cipherToSave(), model::saveFingerprint) else model.forgetFingerprint()
                        }
                    }
                    add { Option(R.drawable.lock_clock, stringResource(R.string.lock_after_leaving), DELAYS.find { it.first == settings.lockDelay }?.let { stringResource(it.second) }, { askDelay = true }) }
                    add { Option(R.drawable.timer, stringResource(R.string.lock_idle), IDLE.find { it.first == settings.lockIdle }?.let { stringResource(it.second) }, { askIdle = true }) }
                    add { Toggle(R.drawable.smartphone, R.string.lock_on_screen_off, null, settings.lockOnScreenOff) { settings.lockOnScreenOff = it } }
                },
            )
            if (autofill?.isAutofillSupported == true) Part(
                R.string.autofill,
                listOfNotNull({
                    Toggle(R.drawable.password, R.string.autofill_row, if (fillsIn) R.string.autofill_on else R.string.autofill_off, fillsIn) {
                        if (it) try {
                            activity.startActivity(Intent(ACTION_REQUEST_SET_AUTOFILL_SERVICE, "package:${activity.packageName}".toUri()))
                        } catch (_: ActivityNotFoundException) {
                            Toast.makeText(activity, R.string.no_app, Toast.LENGTH_SHORT).show()
                        } else {
                            autofill.disableAutofillServices()
                            fillsIn = false
                        }
                    }
                }, if (fillsIn && hasChrome) ({ Option(R.drawable.open_in_new, stringResource(R.string.chrome_row), stringResource(R.string.chrome_text), {
                    // This page is there since Chrome 135; before, the user has to find it in the settings of Chrome.
                    val page = Intent(Intent.ACTION_APPLICATION_PREFERENCES).setPackage(CHROME)
                        .addCategory(Intent.CATEGORY_DEFAULT).addCategory(Intent.CATEGORY_APP_BROWSER).addCategory(Intent.CATEGORY_PREFERENCE)
                    try {
                        activity.startActivity(page)
                    } catch (_: ActivityNotFoundException) {
                        activity.packageManager.getLaunchIntentForPackage(CHROME)?.let(activity::startActivity)
                    }
                }) }) else null),
            )
            Part(
                R.string.database,
                listOf(
                    { Option(R.drawable.encrypted, model.databaseName.orEmpty(), stringResource(R.string.other_database), { (activity as MainActivity).pickDatabase.launch(arrayOf("*/*")) }) },
                    { Option(R.drawable.key, stringResource(R.string.change_master_password), stringResource(R.string.change_master_password_text), { changingKey = true }) },
                    {
                        val folder = settings.backupFolder.takeIf { it.isNotEmpty() }?.let { folderName(it) }
                        Option(R.drawable.save, stringResource(R.string.backups), folder?.let { stringResource(R.string.backups_on, it) } ?: stringResource(R.string.backups_off), {
                            (activity as MainActivity).pickBackupFolder.launch(null)
                        }) {
                            if (folder != null) TextButton({
                                runCatching { activity.contentResolver.releasePersistableUriPermission(settings.backupFolder.toUri(), Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION) }
                                settings.backupFolder = ""
                            }) { Text(stringResource(R.string.turn_off)) }
                        }
                    },
                ),
            )
            val updater = model.updater
            Part(
                if (BuildConfig.UPDATES) R.string.updates else R.string.about,
                listOfNotNull(
                    if (BuildConfig.UPDATES) { { Toggle(R.drawable.system_update, R.string.check_updates, null, settings.checkUpdates) { settings.checkUpdates = it } } } else null,
                    {
                        val state = when (updater.state) {
                            Updater.State.CHECKING -> R.string.checking
                            Updater.State.LATEST -> R.string.latest
                            Updater.State.NO_ANSWER -> R.string.no_answer
                            else -> R.string.check_now
                        }
                        Option(R.drawable.info, "KiPass ${BuildConfig.VERSION_NAME}", if (BuildConfig.UPDATES) stringResource(state) else null, updater::check)
                    },
                ),
            )
        }
    }
    if (askTheme) Choice(R.string.theme, THEMES, settings.theme, { askTheme = false }) { settings.theme = it }
    if (askDelay) Choice(R.string.lock_after_leaving, DELAYS, settings.lockDelay, { askDelay = false }) { settings.lockDelay = it }
    if (askIdle) Choice(R.string.lock_idle, IDLE, settings.lockIdle, { askIdle = false }) { settings.lockIdle = it }
    if (changingKey) NewPasswordDialog(model, R.string.change_master_password, R.string.change_master_password_warning, false, { changingKey = false }) { _, password -> model.changeKey(password) }
    if (removePin) AlertDialog(
        { removePin = false },
        { TextButton({ removePin = false; model.forgetPin(); settings.pinDeclined = true }) { Text(stringResource(R.string.remove)) } },
        dismissButton = { TextButton({ removePin = false }) { Text(stringResource(R.string.cancel)) } },
        title = { Text(stringResource(R.string.remove_pin_question)) },
        text = { Text(stringResource(R.string.remove_pin_text)) },
    )
}

@Composable
private fun Choice(title: Int, options: List<Pair<Int, Int>>, chosen: Int, close: () -> Unit, choose: (Int) -> Unit) = AlertDialog(
    close,
    { TextButton(close) { Text(stringResource(R.string.cancel)) } },
    title = { Text(stringResource(title)) },
    text = {
        Column {
            for ((value, name) in options) Row(
                Modifier.fillMaxWidth().selectable(chosen == value, role = Role.RadioButton) { choose(value); close() }.heightIn(min = 48.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                RadioButton(chosen == value, null)
                Text(stringResource(name), Modifier.padding(start = 12.dp), style = MaterialTheme.typography.bodyLarge)
            }
        }
    },
)

@Composable
private fun Part(title: Int, rows: List<@Composable () -> Unit>) {
    Text(stringResource(title), Modifier.padding(start = 4.dp, top = 16.dp, bottom = 6.dp), color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.titleSmall)
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        rows.forEachIndexed { i, row ->
            Surface(Modifier.fillMaxWidth(), lineShape(i, rows.size), MaterialTheme.colorScheme.surfaceBright) { row() }
        }
    }
}

@Composable
private fun Option(icon: Int, title: String, text: String?, onClick: () -> Unit, trailing: @Composable () -> Unit = {}) =
    Content(icon, title, text, Modifier.clickable(onClick = onClick), trailing)

@Composable
private fun Toggle(icon: Int, title: Int, text: Int?, on: Boolean, onChange: (Boolean) -> Unit) =
    Content(icon, stringResource(title), text?.let { stringResource(it) }, Modifier.toggleable(on, role = Role.Switch, onValueChange = onChange)) { Switch(on, null) }

@Composable
private fun Content(icon: Int, title: String, text: String?, action: Modifier, trailing: @Composable () -> Unit) {
    Row(action.heightIn(min = 68.dp).padding(horizontal = 18.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(painterResource(icon), null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
        Column(Modifier.weight(1f).padding(horizontal = 18.dp)) {
            Text(title, style = MaterialTheme.typography.bodyLarge)
            if (text != null) Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        }
        trailing()
    }
}

/** The last part of a folder address from the system picker, for example "Download/KiPass". */
private fun folderName(uri: String) = android.net.Uri.decode(uri.substringAfterLast("/tree/")).substringAfter(':').ifEmpty { "/" }

/** A new master password, typed twice: a typing error would lock the database for good. With [named], also a name. */
@Composable
internal fun NewPasswordDialog(model: AppModel, title: Int, text: Int, named: Boolean, close: () -> Unit, done: (String, String) -> Unit) {
    var name by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var repeat by remember { mutableStateOf("") }
    var visible by remember { mutableStateOf(false) }
    val differ = repeat.isNotEmpty() && repeat != password
    val hide = if (visible) VisualTransformation.None else PasswordVisualTransformation()
    val keys = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false)
    AlertDialog(
        close,
        { TextButton({ close(); done(name.trim(), password) }, enabled = password.isNotEmpty() && password == repeat && (!named || name.isNotBlank())) { Text(stringResource(R.string.ok)) } },
        dismissButton = { TextButton(close) { Text(stringResource(R.string.cancel)) } },
        title = { Text(stringResource(title)) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(stringResource(text), style = MaterialTheme.typography.bodyMedium)
                if (named) OutlinedTextField(name, { name = it; model.onTouched() }, label = { Text(stringResource(R.string.database_name)) }, singleLine = true)
                OutlinedTextField(
                    password, { password = it; model.onTouched() },
                    label = { Text(stringResource(R.string.master_password)) }, singleLine = true, visualTransformation = hide, keyboardOptions = keys,
                    trailingIcon = {
                        IconButton({ visible = !visible }) {
                            Icon(painterResource(if (visible) R.drawable.visibility_off else R.drawable.visibility), stringResource(if (visible) R.string.hide_password else R.string.show_password))
                        }
                    },
                )
                OutlinedTextField(
                    repeat, { repeat = it; model.onTouched() },
                    label = { Text(stringResource(R.string.repeat_password)) }, singleLine = true, visualTransformation = hide, keyboardOptions = keys,
                    isError = differ, supportingText = if (differ) { { Text(stringResource(R.string.passwords_differ)) } } else null,
                )
                if (password.isNotEmpty()) Quality(password)
            }
        },
    )
}
