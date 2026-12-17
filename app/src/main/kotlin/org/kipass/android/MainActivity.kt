package org.kipass.android

import android.app.Activity
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface

/** No screenshots, no picture in the list of recent apps, no windows of other apps on top. Debug builds only ever open test databases. */
fun Activity.protectScreen() {
    if (Build.VERSION.SDK_INT >= 31) window.setHideOverlayWindows(true)
    if (!BuildConfig.DEBUG) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
}

class MainActivity : ComponentActivity() {
    override fun onUserInteraction() = model.onTouched()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        protectScreen()
        setContent {
            KiPassTheme {
                Surface(color = MaterialTheme.colorScheme.surfaceContainer) {
                    val root = model.root
                    if (root == null) {
                        LockedScreen(model)
                    } else if (model.offerPin) {
                        NewPinScreen(model, R.string.not_now, onDismiss = { model.offerPin = false; model.settings.pinDeclined = true })
                    } else {
                        AnimatedContent(
                            if (model.settingsOpen) model.settings else model.entry,
                            transitionSpec = {
                                val side = if (targetState != null) 1 else -1
                                (slideInHorizontally { side * it / 6 } + fadeIn()) togetherWith (slideOutHorizontally { -side * it / 6 } + fadeOut())
                            },
                            label = "screen",
                        ) { shown ->
                            when (shown) {
                                is Settings -> SettingsScreen(model)
                                is Entry -> {
                                    BackHandler { model.entry = null }
                                    EntryScreen(shown, onBack = { model.entry = null })
                                }
                                else -> ListScreen(model, root)
                            }
                        }
                    }
                }
            }
        }
    }
}
