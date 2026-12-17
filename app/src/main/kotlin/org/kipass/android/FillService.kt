package org.kipass.android

import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.os.CancellationSignal
import android.service.autofill.AutofillService
import android.service.autofill.Dataset
import android.service.autofill.FillCallback
import android.service.autofill.FillRequest
import android.service.autofill.FillResponse
import android.service.autofill.SaveCallback
import android.service.autofill.SaveRequest
import android.widget.RemoteViews

/**
 * Offers one line, "KiPass", under a login field. It is the same whether the database is open or
 * not and whether there is an entry or not; everything else happens in [FillActivity] after a tap.
 */
class FillService : AutofillService() {
    private var requests = 0

    @Suppress("DEPRECATION") // The newer builders need Android 13.
    override fun onFillRequest(request: FillRequest, cancellation: CancellationSignal, callback: FillCallback) {
        val form = readForm(request.fillContexts.last().structure)
        if (form == null || form.app == packageName || model.databaseName == null) return callback.onSuccess(null)
        val intent = Intent(this, FillActivity::class.java)
            .putExtra("app", form.app).putExtra("site", form.site).putExtra("insecure", form.insecure)
            .putExtra("user", form.user).putExtra("password", form.password)
        // Mutable, because Android adds the state of the form to it.
        val flags = PendingIntent.FLAG_CANCEL_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
        val open = PendingIntent.getActivity(this, requests++, intent, flags)
        val line = RemoteViews(packageName, R.layout.autofill_line).apply { setTextViewText(R.id.target, form.site ?: appLabel(form.app)) }
        val dataset = Dataset.Builder(line).setAuthentication(open.intentSender)
        listOfNotNull(form.user, form.password).forEach { dataset.setValue(it, null) }
        callback.onSuccess(FillResponse.Builder().addDataset(dataset.build()).build())
    }

    /** Never called: KiPass does not ask to save yet. */
    override fun onSaveRequest(request: SaveRequest, callback: SaveCallback) = callback.onSuccess()
}
