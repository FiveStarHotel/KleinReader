param([Parameter(Mandatory=$true)][string]$InputPath,[Parameter(Mandatory=$true)][string]$OutputPath)
$ErrorActionPreference='Stop'
$word=$null; $doc=$null; $ownedProcess=$null; $cleanShutdown=$false
try {
    if (!(Test-Path -LiteralPath $InputPath -PathType Leaf)) { throw 'Input file not found.' }
    $before=@(Get-Process WINWORD -ErrorAction SilentlyContinue | ForEach-Object Id)
    $word=New-Object -ComObject Word.Application
    # Never modify or close an instance that existed before this job.
    $new=@(Get-Process WINWORD -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $before })
    if($new.Count -ne 1){throw 'Cannot verify a new isolated Word instance; close Word and retry.'}
    $ownedProcess=$new[0]
    $word.AutomationSecurity=3
    $word.DisplayAlerts=0
    $word.Visible=$false
    $doc=$word.Documents.Open($InputPath,$false,$true,$false)
    $doc.ExportAsFixedFormat($OutputPath,17,$false)
    if(!(Test-Path -LiteralPath $OutputPath)){throw 'Word did not export a PDF.'}
} catch {
    Write-Output $_.Exception.Message
    exit 1
} finally {
    if($doc){try{$doc.Close(0)}catch{}; [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($doc); $doc=$null}
    if($word){
        if($ownedProcess){try{if($word.Documents.Count -eq 0){$save=0; $word.Quit([ref]$save); $cleanShutdown=$true}}catch{}}
        [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($word); $word=$null
    }
    [GC]::Collect(); [GC]::WaitForPendingFinalizers()
    # A just-created, hidden COM instance may remain alive after Quit. Only
    # dispose this specific process object if it has already accepted Quit,
    # contained no documents, and has no interactive window.
    if($cleanShutdown -and $ownedProcess){
        try { if(!$ownedProcess.WaitForExit(2500)){ $ownedProcess.Refresh(); if($ownedProcess.MainWindowHandle -eq 0){$ownedProcess.Kill(); $ownedProcess.WaitForExit(2500)|Out-Null} } } catch {}
    }
}
