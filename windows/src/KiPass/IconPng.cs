using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.Text.RegularExpressions;

namespace KiPass;

/// The picture KeePass shows for an icon of the KiPass set: the symbol drawn into a 64 px PNG, as the Android app does.
internal static class IconPng
{
    public static byte[] Render(string drawable)
    {
        var path = new GraphicsPath(FillMode.Winding);
        PointF cur = default, start = default;
        var nums = new List<float>();
        char cmd = ' ';
        // The vectors are 960 units wide and use M, L, Q and Z only; they fit a 56 px square with a 4 px margin.
        const float s = 56f / 960f;
        PointF P(float x, float y) => new(4 + x * s, 4 + y * s);
        void Flush()
        {
            switch (cmd)
            {
                case 'M': cur = start = P(nums[0], nums[1]); path.StartFigure(); break;
                case 'L': var l = P(nums[0], nums[1]); path.AddLine(cur, l); cur = l; break;
                case 'Q':
                    var q = P(nums[0], nums[1]);
                    var e = P(nums[2], nums[3]);
                    // A quadratic curve as the equal cubic one.
                    path.AddBezier(cur, new PointF(cur.X + 2f / 3 * (q.X - cur.X), cur.Y + 2f / 3 * (q.Y - cur.Y)), new PointF(e.X + 2f / 3 * (q.X - e.X), e.Y + 2f / 3 * (q.Y - e.Y)), e);
                    cur = e;
                    break;
                case 'Z': path.CloseFigure(); cur = start; break;
            }
            nums.Clear();
        }
        foreach (Match m in Regex.Matches(IconData.Paths[drawable], @"[MLQZ]|-?\d*\.?\d+"))
        {
            if (char.IsLetter(m.Value[0]))
            {
                cmd = m.Value[0];
                if (cmd == 'Z') Flush();
            }
            else
            {
                nums.Add(float.Parse(m.Value, CultureInfo.InvariantCulture));
                if (nums.Count == (cmd == 'Q' ? 4 : 2)) Flush();
            }
        }
        using var bmp = new Bitmap(64, 64);
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using var brush = new SolidBrush(Color.FromArgb(0xFF, 0x3C, 0x40, 0x43));
            g.FillPath(brush, path);
        }
        using var ms = new MemoryStream();
        bmp.Save(ms, System.Drawing.Imaging.ImageFormat.Png);
        return ms.ToArray();
    }
}
