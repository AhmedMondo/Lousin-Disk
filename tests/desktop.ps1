param([switch]$ScanSource,[string]$Exe = "$PSScriptRoot\..\target\release\lousin-disk.exe")
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$process = Start-Process -FilePath (Resolve-Path $Exe).Path -PassThru
function Find-LousinElement([string[]]$Names) {
 for ($attempt=0;$attempt -lt 45;$attempt++) {
  $process.Refresh()
  if ($process.HasExited) { throw "Application exited before UI loaded" }
  if ($process.MainWindowHandle -ne 0) {
   $win = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
   foreach ($name in $Names) {
    $condition = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty,$name)
    $item = $win.FindFirst([Windows.Automation.TreeScope]::Descendants,$condition)
    if ($item) { return $item }
   }
  }
  Start-Sleep -Milliseconds 400
 }
 throw "UI not found: $Names"
}
try {
 $item=Find-LousinElement @("Settings","الإعدادات")
 $item.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
 $null=Find-LousinElement @("Language • اللغة")
 $item=Find-LousinElement @("Dashboard","لوحة المعلومات")
 $item.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
 $null=Find-LousinElement @("Scan folder","فحص مجلد")
 Write-Output "Native navigation OK"
 if ($ScanSource) {
   $item=Find-LousinElement @("My Drives","الأقراص")
   $item.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
   $inputElement=Find-LousinElement @("Folder path")
   $source=(Resolve-Path "$PSScriptRoot\..\src").Path
   $inputElement.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue($source)
   $item=Find-LousinElement @("Scan path","فحص المسار")
   $item.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
   $null=Find-LousinElement @($source)
   $item=Find-LousinElement @("Largest Files","أكبر الملفات")
   $item.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
   $null=Find-LousinElement @("Views.tsx","views.css","main.tsx","Table.tsx")
   Write-Output "Source scan and native file table OK"
 }
} finally {if (!$process.HasExited){$null=$process.CloseMainWindow()}}
