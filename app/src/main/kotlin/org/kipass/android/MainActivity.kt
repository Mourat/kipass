package org.kipass.android

import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface

class MainActivity : ComponentActivity() {
    private val model: AppModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // No screenshots and no picture in the list of recent apps. Debug builds only ever open test databases.
        if (!BuildConfig.DEBUG) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        setContent {
            KiPassTheme {
                Surface(color = MaterialTheme.colorScheme.surfaceContainer) {
                    val root = model.root
                    if (root == null) {
                        UnlockScreen(model)
                    } else {
                        AnimatedContent(
                            model.entry,
                            transitionSpec = {
                                val side = if (targetState != null) 1 else -1
                                (slideInHorizontally { side * it / 6 } + fadeIn()) togetherWith (slideOutHorizontally { -side * it / 6 } + fadeOut())
                            },
                            label = "screen",
                        ) { entry ->
                            if (entry == null) {
                                ListScreen(model, root)
                            } else {
                                BackHandler { model.entry = null }
                                EntryScreen(entry, onBack = { model.entry = null })
                            }
                        }
                    }
                }
            }
        }
    }
}
