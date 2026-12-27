# Draws the app icon: a white check on a green rounded square.
# Writes assets/icon.ico (for the exe) and assets/icon.png (for the window).
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$assets = Join-Path (Split-Path $PSScriptRoot) 'assets'
New-Item -ItemType Directory -Force $assets | Out-Null

function New-Icon([int]$size) {
    $image = New-Object Drawing.Bitmap $size, $size, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $graphics = [Drawing.Graphics]::FromImage($image)
    $graphics.SmoothingMode = 'AntiAlias'
    $graphics.PixelOffsetMode = 'HighQuality'

    $round = [single]($size * 0.44)
    $far = [single]($size - $round)
    $square = New-Object Drawing.Drawing2D.GraphicsPath
    $square.AddArc(0, 0, $round, $round, 180, 90)
    $square.AddArc($far, 0, $round, $round, 270, 90)
    $square.AddArc($far, $far, $round, $round, 0, 90)
    $square.AddArc(0, $far, $round, $round, 90, 90)
    $square.CloseFigure()
    $green = New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml('#2F6F5E'))
    $graphics.FillPath($green, $square)

    # Thicker in proportion when small, so that the check does not fade.
    $width = [single]([Math]::Max($size * 0.115, 2.2))
    $pen = New-Object Drawing.Pen ([Drawing.Color]::White), $width
    $pen.StartCap = 'Round'; $pen.EndCap = 'Round'; $pen.LineJoin = 'Round'
    $points = [Drawing.PointF[]]@(
        (New-Object Drawing.PointF ([single]($size * 0.26)), ([single]($size * 0.52))),
        (New-Object Drawing.PointF ([single]($size * 0.43)), ([single]($size * 0.69))),
        (New-Object Drawing.PointF ([single]($size * 0.75)), ([single]($size * 0.34))))
    $graphics.DrawLines($pen, $points)

    $pen.Dispose(); $green.Dispose(); $square.Dispose(); $graphics.Dispose()
    $image
}

function Get-Png($image) {
    $stream = New-Object IO.MemoryStream
    $image.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
    , $stream.ToArray()
}

# The classic icon bitmap: header, BGRA rows from the bottom up, then an empty mask.
function Get-Dib($image) {
    $size = $image.Width
    $stream = New-Object IO.MemoryStream
    $writer = New-Object IO.BinaryWriter $stream
    $writer.Write([int]40); $writer.Write([int]$size); $writer.Write([int]($size * 2))
    $writer.Write([int16]1); $writer.Write([int16]32)
    foreach ($i in 1..6) { $writer.Write([int]0) }
    for ($y = $size - 1; $y -ge 0; $y--) {
        for ($x = 0; $x -lt $size; $x++) { $writer.Write([int]$image.GetPixel($x, $y).ToArgb()) }
    }
    $writer.Write((New-Object byte[] ([Math]::Floor(($size + 31) / 32) * 4 * $size)))
    , $stream.ToArray()
}

$sizes = 16, 24, 32, 48, 256
$pictures = foreach ($size in $sizes) {
    $image = New-Icon $size
    if ($size -eq 256) { $image.Save((Join-Path $assets 'icon.png')); , (Get-Png $image) }
    else { , (Get-Dib $image) }
    $image.Dispose()
}

$stream = New-Object IO.MemoryStream
$writer = New-Object IO.BinaryWriter $stream
$writer.Write([int16]0); $writer.Write([int16]1); $writer.Write([int16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
foreach ($i in 0..($sizes.Count - 1)) {
    # A width or height of 256 is written as 0.
    $writer.Write([byte]($sizes[$i] % 256)); $writer.Write([byte]($sizes[$i] % 256))
    $writer.Write([int16]0); $writer.Write([int16]1); $writer.Write([int16]32)
    $writer.Write([int]$pictures[$i].Length); $writer.Write([int]$offset)
    $offset += $pictures[$i].Length
}
foreach ($picture in $pictures) { $writer.Write([byte[]]$picture) }
[IO.File]::WriteAllBytes((Join-Path $assets 'icon.ico'), $stream.ToArray())
