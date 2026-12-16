package sh.calvin.openqr.benchmark

import android.graphics.BitmapFactory
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.google.android.gms.tasks.Tasks
import com.google.mlkit.vision.barcode.BarcodeScannerOptions
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.common.InputImage
import java.io.File
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Reads every image `export-frames.mjs` wrote with ML Kit's bundled barcode
 * scanner, the QR reader behind Google's code scanner on Android, and writes
 * `mlkit.json` to the app's files: file name to the texts found and the time
 * each call took.
 */
@RunWith(AndroidJUnit4::class)
class MlKitScan {
    @Test
    fun scanEveryFrame() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val assets = instrumentation.context.assets
        val repeats = InstrumentationRegistry.getArguments().getString("repeats", "3").toInt()
        val scanner = BarcodeScanning.getClient(
            BarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).build(),
        )

        val scans = JSONObject()
        for (file in assets.list("")!!.filter { it.endsWith(".png") }.sorted()) {
            val bitmap = assets.open(file).use(BitmapFactory::decodeStream)
            val image = InputImage.fromBitmap(bitmap, 0)
            val texts = JSONArray()
            val ms = JSONArray()
            var error: String? = null
            repeat(repeats) { pass ->
                val start = System.nanoTime()
                try {
                    val codes = Tasks.await(scanner.process(image))
                    if (pass == 0) codes.mapNotNull { it.rawValue }.forEach(texts::put)
                } catch (cause: Exception) {
                    error = cause.toString()
                }
                ms.put((System.nanoTime() - start) / 1e6)
            }
            scans.put(file, JSONObject().put("texts", texts).put("ms", ms).putOpt("error", error))
        }
        scanner.close()
        File(instrumentation.targetContext.filesDir, "mlkit.json").writeText(scans.toString())
    }
}
