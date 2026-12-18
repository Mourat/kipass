package org.kipass.android

import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.LocalActivity
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Color.Companion.Transparent
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.toArgb

/**
 * Always the KiPass palette. The dynamic colours of Android are grey on many phones: Samsung gives
 * a pale default until the user turns on the colour palette in the wallpaper settings.
 */
@Composable
fun KiPassTheme(content: @Composable () -> Unit) {
    val activity = LocalActivity.current as ComponentActivity
    val chosen = activity.model.settings.theme
    val dark = if (chosen == 0) isSystemInDarkTheme() else chosen == 2
    // The icons in the status bar must stay readable on the chosen theme.
    LaunchedEffect(dark) {
        val bars = SystemBarStyle.auto(Transparent.toArgb(), Transparent.toArgb()) { dark }
        activity.enableEdgeToEdge(bars, bars)
    }
    MaterialTheme(colorScheme = if (dark) Dark else Light, content = content)
}

/** Colours of a round badge and the icon in it. */
class Tint(val container: Color, val icon: Color)

/** The same name always gets the same colour. */
@Composable
fun tint(name: String): Tint {
    val tints = if (MaterialTheme.colorScheme.surface.luminance() < 0.5f) DarkTints else LightTints
    return tints[name.hashCode().mod(tints.size)]
}

// Made with the Material 3 "vibrant" rules from the colour of the app icon, #1F6586.
// The light surfaces are lighter than the rules give: white cards on a pale blue page.
private val Light = lightColorScheme(
    primary = Color(0xFF00658B),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFC4E7FF),
    onPrimaryContainer = Color(0xFF004C6A),
    inversePrimary = Color(0xFF7DD0FF),
    secondary = Color(0xFF446081),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFD1E4FF),
    onSecondaryContainer = Color(0xFF2B4968),
    tertiary = Color(0xFF62539E),
    onTertiary = Color(0xFFFFFFFF),
    tertiaryContainer = Color(0xFFE7DEFF),
    onTertiaryContainer = Color(0xFF4A3B84),
    background = Color(0xFFF5FAFF),
    onBackground = Color(0xFF111D24),
    surface = Color(0xFFF5FAFF),
    onSurface = Color(0xFF111D24),
    surfaceVariant = Color(0xFFD1E5F4),
    onSurfaceVariant = Color(0xFF374955),
    surfaceTint = Color(0xFF00658B),
    inverseSurface = Color(0xFF26323A),
    inverseOnSurface = Color(0xFFE5F2FD),
    error = Color(0xFFBA1A1A),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFFFDAD6),
    onErrorContainer = Color(0xFF93000A),
    outline = Color(0xFF677A86),
    outlineVariant = Color(0xFFB6C9D7),
    scrim = Color(0xFF000000),
    surfaceBright = Color(0xFFFFFFFF),
    surfaceDim = Color(0xFFCFDCE6),
    surfaceContainer = Color(0xFFEDF4FA),
    surfaceContainerHigh = Color(0xFFE6EFF7),
    surfaceContainerHighest = Color(0xFFE0EBF4),
    surfaceContainerLow = Color(0xFFF3F8FC),
    surfaceContainerLowest = Color(0xFFFFFFFF),
)

private val Dark = darkColorScheme(
    primary = Color(0xFF7DD0FF),
    onPrimary = Color(0xFF00344A),
    primaryContainer = Color(0xFF004C6A),
    onPrimaryContainer = Color(0xFFC4E7FF),
    inversePrimary = Color(0xFF00658B),
    secondary = Color(0xFFACC9EF),
    onSecondary = Color(0xFF123250),
    secondaryContainer = Color(0xFF2B4968),
    onSecondaryContainer = Color(0xFFD1E4FF),
    tertiary = Color(0xFFCBBEFF),
    onTertiary = Color(0xFF33236C),
    tertiaryContainer = Color(0xFF4A3B84),
    onTertiaryContainer = Color(0xFFE7DEFF),
    background = Color(0xFF08151C),
    onBackground = Color(0xFFD7E4EF),
    surface = Color(0xFF08151C),
    onSurface = Color(0xFFD7E4EF),
    surfaceVariant = Color(0xFF374955),
    onSurfaceVariant = Color(0xFFB6C9D7),
    surfaceTint = Color(0xFF7DD0FF),
    inverseSurface = Color(0xFFD7E4EF),
    inverseOnSurface = Color(0xFF26323A),
    error = Color(0xFFFFB4AB),
    onError = Color(0xFF690005),
    errorContainer = Color(0xFF93000A),
    onErrorContainer = Color(0xFFFFDAD6),
    outline = Color(0xFF8093A1),
    outlineVariant = Color(0xFF374955),
    scrim = Color(0xFF000000),
    surfaceBright = Color(0xFF2F3B43),
    surfaceDim = Color(0xFF08151C),
    surfaceContainer = Color(0xFF152129),
    surfaceContainerHigh = Color(0xFF1F2B33),
    surfaceContainerHighest = Color(0xFF2A363E),
    surfaceContainerLow = Color(0xFF111D24),
    surfaceContainerLowest = Color(0xFF041017),
)

private val LightTints = listOf(
    Tint(Color(0xFFFFCBC5), Color(0xFF87201B)),
    Tint(Color(0xFFFFCE9F), Color(0xFF693C00)),
    Tint(Color(0xFFEED768), Color(0xFF524700)),
    Tint(Color(0xFF9FE8A5), Color(0xFF00531F)),
    Tint(Color(0xFF75E8F3), Color(0xFF004F55)),
    Tint(Color(0xFFBED9FF), Color(0xFF00497F)),
    Tint(Color(0xFFDFD0FF), Color(0xFF522CA2)),
    Tint(Color(0xFFFFC7E6), Color(0xFF7F1B65)),
)

private val DarkTints = listOf(
    Tint(Color(0xFF8D3129), Color(0xFFFFE2DE)),
    Tint(Color(0xFF764400), Color(0xFFFFE3CB)),
    Tint(Color(0xFF5C5000), Color(0xFFF9E99D)),
    Tint(Color(0xFF005D24), Color(0xFFC6F4C6)),
    Tint(Color(0xFF005960), Color(0xFFB3F3FA)),
    Tint(Color(0xFF00528E), Color(0xFFDCE9FF)),
    Tint(Color(0xFF5A3E9C), Color(0xFFEEE4FF)),
    Tint(Color(0xFF84306A), Color(0xFFFFE0EF)),
)
