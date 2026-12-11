// java -cp <ZXing core and Gson jars> Scan.java <frames>
import com.google.gson.Gson;
import com.google.zxing.BinaryBitmap;
import com.google.zxing.DecodeHintType;
import com.google.zxing.NotFoundException;
import com.google.zxing.RGBLuminanceSource;
import com.google.zxing.Result;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.multi.qrcode.QRCodeMultiReader;
import java.awt.image.BufferedImage;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import javax.imageio.ImageIO;

class Scan {
    record Frame(String file) {}
    record Reading(List<String> texts, List<Double> ms) {}

    private final QRCodeMultiReader reader = new QRCodeMultiReader();
    private final Map<DecodeHintType, Object> hints = Map.of(DecodeHintType.TRY_HARDER, true);

    private List<String> scan(int[] rgb, int width, int height) {
        var source = new RGBLuminanceSource(width, height, rgb);
        var bitmap = new BinaryBitmap(new HybridBinarizer(source));
        try {
            return Arrays.stream(reader.decodeMultiple(bitmap, hints)).map(Result::getText).toList();
        } catch (NotFoundException miss) {
            return List.of();
        }
    }

    public static void main(String[] args) throws Exception {
        Path directory = Path.of(args[0]);
        var gson = new Gson();
        var frames = gson.fromJson(Files.readString(directory.resolve("manifest.json")), Frame[].class);
        var scans = new LinkedHashMap<String, Reading>();
        var scanner = new Scan();
        for (Frame frame : frames) {
            BufferedImage image = ImageIO.read(directory.resolve(frame.file()).toFile());
            int width = image.getWidth(), height = image.getHeight();
            int[] rgb = image.getRGB(0, 0, width, height, null, 0, width);
            if (scans.isEmpty()) {
                for (int i = 0; i < 3; i++) scanner.scan(rgb, width, height);
            }
            long start = System.nanoTime();
            List<String> texts = scanner.scan(rgb, width, height);
            double ms = (System.nanoTime() - start) / 1e6;
            scans.put(frame.file(), new Reading(texts, List.of(ms)));
        }
        gson.toJson(scans, System.out);
    }
}
