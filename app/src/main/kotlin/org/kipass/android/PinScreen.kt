package org.kipass.android

import android.os.Build
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.contentColorFor
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle

const val MIN_PIN = 4
private const val MAX_PIN = 12

/** Whatever opens the database now: the PIN, or the master password. */
@Composable
fun LockedScreen(model: AppModel) = if (model.pinSet && !model.usePassword) PinScreen(model) else UnlockScreen(model)

@Composable
private fun PinScreen(model: AppModel) {
    val activity = LocalActivity.current
    val ask = {
        if (Build.VERSION.SDK_INT >= 30 && activity != null && !model.busy) {
            val cipher = model.unlocker.cipherToOpen()
            if (cipher == null) model.forgetFingerprint() else askFingerprint(activity, cipher, model::openWithFingerprint)
        }
    }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(model.fingerprintSet) {
        if (model.fingerprintSet) lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) { ask() }
    }
    PinPad(
        title = model.databaseName.orEmpty(),
        text = model.error?.let { stringResource(it, model.unlocker.attemptsLeft) } ?: stringResource(R.string.pin_enter),
        isError = model.error != null,
        busy = model.busy,
        onFingerprint = if (model.fingerprintSet) ask else null,
        onPin = model::openWithPin,
    ) {
        TextButton({ model.error = null; model.usePassword = true }, enabled = !model.busy) { Text(stringResource(R.string.use_master_password)) }
    }
}

/** Asks for a new PIN twice. */
@Composable
fun NewPinScreen(model: AppModel, dismissText: Int, onDismiss: () -> Unit, onDone: () -> Unit = {}) {
    var first by remember { mutableStateOf<String?>(null) }
    var differs by remember { mutableStateOf(false) }
    PinPad(
        title = stringResource(if (first == null) R.string.pin_create else R.string.pin_repeat),
        text = stringResource(if (differs) R.string.pin_differs else R.string.pin_create_text),
        isError = differs,
        busy = false,
        onFingerprint = null,
        onPin = {
            when (first) {
                null -> first = it
                it -> {
                    model.setPin(it)
                    onDone()
                }
                else -> first = null
            }
            differs = first == null
        },
    ) {
        TextButton(onDismiss) { Text(stringResource(dismissText)) }
    }
}

@Composable
private fun PinPad(title: String, text: String, isError: Boolean, busy: Boolean, onFingerprint: (() -> Unit)?, onPin: (String) -> Unit, below: @Composable () -> Unit) {
    var pin by remember { mutableStateOf("") }
    val colors = MaterialTheme.colorScheme
    Column(
        Modifier.fillMaxSize().safeDrawingPadding().verticalScroll(rememberScrollState()).padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        IconBadge(IconRef(52, null), 72.dp, colors.primaryContainer)
        Text(title, Modifier.padding(top = 16.dp, bottom = 8.dp), style = MaterialTheme.typography.headlineSmall, textAlign = TextAlign.Center)
        Text(
            text,
            Modifier.heightIn(min = 64.dp).widthIn(max = 340.dp),
            color = if (isError) colors.error else colors.onSurfaceVariant,
            style = MaterialTheme.typography.bodyMedium,
            textAlign = TextAlign.Center,
        )
        val entered = stringResource(R.string.pin_digits, pin.length)
        Row(
            Modifier.height(40.dp).semantics { contentDescription = entered },
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (busy) CircularProgressIndicator(Modifier.size(28.dp), strokeWidth = 3.dp)
            else repeat(maxOf(pin.length, MIN_PIN)) { i ->
                Surface(Modifier.size(14.dp), CircleShape, if (i < pin.length) colors.primary else colors.outlineVariant) {}
            }
        }
        Spacer(Modifier.height(16.dp))
        val digit = @Composable { d: Char -> Key({ if (pin.length < MAX_PIN) pin += d }, !busy) { Text(d.toString(), style = MaterialTheme.typography.headlineMedium) } }
        for (row in listOf("123", "456", "789")) KeyRow { row.forEach { digit(it) } }
        KeyRow {
            if (pin.isNotEmpty() || onFingerprint == null) {
                Key({ pin = pin.dropLast(1) }, !busy && pin.isNotEmpty(), Color.Transparent) { Icon(painterResource(R.drawable.backspace), stringResource(R.string.delete_digit)) }
            } else {
                Key(onFingerprint, !busy, Color.Transparent) { Icon(painterResource(R.drawable.fingerprint), stringResource(R.string.fingerprint), Modifier.size(32.dp)) }
            }
            digit('0')
            Key({ onPin(pin); pin = "" }, !busy && pin.length >= MIN_PIN, colors.primary) { Icon(painterResource(R.drawable.check), stringResource(R.string.done), Modifier.size(28.dp)) }
        }
        Spacer(Modifier.height(12.dp))
        below()
    }
}

@Composable
private fun KeyRow(keys: @Composable () -> Unit) = Row(Modifier.padding(vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(20.dp)) { keys() }

@Composable
private fun Key(onClick: () -> Unit, enabled: Boolean, color: Color = MaterialTheme.colorScheme.surfaceBright, content: @Composable () -> Unit) {
    val haptic = LocalHapticFeedback.current
    val shade = if (enabled || color == Color.Transparent) color else MaterialTheme.colorScheme.surfaceContainerHighest
    Surface(
        { haptic.performHapticFeedback(HapticFeedbackType.KeyboardTap); onClick() },
        Modifier.size(72.dp),
        enabled,
        CircleShape,
        shade,
        if (enabled) contentColorFor(color).takeIf { color != Color.Transparent } ?: MaterialTheme.colorScheme.onSurface
        else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.38f),
    ) {
        Box(contentAlignment = Alignment.Center) { content() }
    }
}
