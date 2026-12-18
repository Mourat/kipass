package org.kipass.android

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import org.json.JSONObject

/** Character sets of the generator: option name, label, on by default. */
private val SETS = listOf(
    Triple("upper", "A–Z", true),
    Triple("lower", "a–z", true),
    Triple("digits", "0–9", true),
    Triple("minus", "-", false),
    Triple("underline", "_", false),
    Triple("space", "␣", false),
    Triple("special", "!#$%&*+…", false),
    Triple("brackets", "[ ] { } ( ) < >", false),
)

/** Makes a password with the chosen length and characters; the options are kept for the next time. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun GeneratorSheet(model: AppModel, onUse: (String) -> Unit, onClose: () -> Unit) {
    val options = remember { runCatching { JSONObject(model.settings.generator) }.getOrDefault(JSONObject()) }
    var length by remember { mutableIntStateOf(options.optInt("length", 20)) }
    val on = remember { SETS.associate { (k, _, d) -> k to mutableStateOf(options.optBoolean(k, d)) } }
    var lookalike by remember { mutableStateOf(options.optBoolean("exclude_lookalike", true)) }
    var unique by remember { mutableStateOf(options.optBoolean("unique", false)) }
    var round by remember { mutableIntStateOf(0) }
    val json = JSONObject().put("length", length).put("exclude_lookalike", lookalike).put("unique", unique)
        .apply { on.forEach { (k, v) -> put(k, v.value) } }.toString()
    val password = remember(json, round) { Native.generate(json) }
    val save = { model.settings.generator = json }

    ModalBottomSheet({ save(); onClose() }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 24.dp).navigationBarsPadding(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(stringResource(R.string.generator), style = MaterialTheme.typography.titleLarge)
            Surface(shape = MaterialTheme.shapes.large, color = MaterialTheme.colorScheme.surfaceContainerHighest) {
                Row(Modifier.fillMaxWidth().heightIn(min = 64.dp).padding(start = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(password ?: stringResource(R.string.no_characters), Modifier.weight(1f).padding(vertical = 12.dp), fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodyLarge)
                    IconButton({ round++; model.onTouched() }) { Icon(painterResource(R.drawable.refresh), stringResource(R.string.new_password)) }
                }
            }
            Quality(password.orEmpty())
            Text(stringResource(R.string.length, length), style = MaterialTheme.typography.titleSmall)
            Slider(length.toFloat(), { length = it.toInt(); model.onTouched() }, valueRange = 4f..64f)
            Text(stringResource(R.string.characters), style = MaterialTheme.typography.titleSmall)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SETS.forEach { (k, label, _) ->
                    val state = on.getValue(k)
                    FilterChip(state.value, { state.value = !state.value; model.onTouched() }, { Text(label) })
                }
            }
            Check(stringResource(R.string.no_lookalike), lookalike) { lookalike = it; model.onTouched() }
            Check(stringResource(R.string.no_repeats), unique) { unique = it; model.onTouched() }
            Button({ save(); password?.let(onUse); onClose() }, Modifier.fillMaxWidth().heightIn(min = 52.dp).padding(bottom = 8.dp), enabled = password != null) {
                Text(stringResource(R.string.use_password))
            }
        }
    }
}

@Composable
private fun Check(label: String, checked: Boolean, onChange: (Boolean) -> Unit) =
    Row(Modifier.fillMaxWidth().toggleable(checked, role = Role.Checkbox, onValueChange = onChange).heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
        Checkbox(checked, null)
        Text(label, Modifier.padding(start = 12.dp), style = MaterialTheme.typography.bodyLarge)
    }

/** Strength of [password] as a bar and in bits; KeePass counts 128 bits and more as very strong. */
@Composable
fun Quality(password: String) {
    val bits = remember(password) { Native.quality(password).toInt() }
    val colors = MaterialTheme.colorScheme
    val (word, color) = when {
        bits < 40 -> R.string.weak to colors.error
        bits < 80 -> R.string.medium to colors.tertiary
        else -> R.string.strong to colors.primary
    }
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        LinearProgressIndicator({ (bits / 128f).coerceIn(0f, 1f) }, Modifier.fillMaxWidth(), color = color, drawStopIndicator = {})
        Text(stringResource(R.string.quality, stringResource(word), bits), style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant)
    }
}
