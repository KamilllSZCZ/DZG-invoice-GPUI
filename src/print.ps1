$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$document = New-Object System.Drawing.Printing.PrintDocument
$dialog = New-Object System.Windows.Forms.PrintDialog
$dialog.Document = $document
$dialog.UseEXDialog = $true
$document.DocumentName = 'Dual Zone Garage'
$pages = @(Get-ChildItem -LiteralPath $env:DZ_PRINT_FOLDER -Filter '*.png' -File | Sort-Object Name)
if (!$pages.Count) { throw 'Missing print pages' }
$script:index = 0
$document.add_PrintPage({
    param($sender, $eventArgs)
    $img = [Drawing.Image]::FromFile($pages[$script:index].FullName)
    try {
        $bounds = $eventArgs.PageSettings.PrintableArea
        $scale = [Math]::Min($bounds.Width / $img.Width, $bounds.Height / $img.Height)
        $width = $scale * $img.Width
        $height = $scale * $img.Height
        $rect = [Drawing.RectangleF]::new(($bounds.Width-$width)/2, ($bounds.Height-$height)/2, $width, $height)
        $eventArgs.Graphics.DrawImage($img, $rect)
        $script:index++
        $eventArgs.HasMorePages = $script:index -lt $pages.Count
    } finally { $img.Dispose() }
})
try {
    if ($dialog.ShowDialog() -ne [Windows.Forms.DialogResult]::OK) { exit 2 }
    $document.Print()
} finally {
    $document.Dispose()
    $dialog.Dispose()
}
