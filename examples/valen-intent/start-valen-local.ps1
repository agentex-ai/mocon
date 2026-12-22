param(
    [string]$ServerExe = "target\valen-decision-runtime-win\bin\llama-server.exe",
    [string]$Model = "target\Valen-Decision-1.5-0.8B-Q5_K_M.gguf",
    [string]$Mmproj = "target\vision-native-limits-Q4_K_M.gguf",
    [string]$BindHost = "127.0.0.1",
    [int]$Port = 9931,
    [int]$Threads = 8,
    [int]$ImageMinTokens = 32,
    [int]$ImageMaxTokens = 64
)

$ErrorActionPreference = "Stop"

$exePath = (Resolve-Path $ServerExe).Path
$modelPath = (Resolve-Path $Model).Path
$mmprojPath = (Resolve-Path $Mmproj).Path

& $exePath `
    -m $modelPath `
    --mmproj $mmprojPath `
    --load-mode none --device none -ngl 0 `
    --host $BindHost --port $Port `
    -c 4096 -b 4096 -ub 4096 -t $Threads --parallel 1 --no-warmup `
    --image-min-tokens $ImageMinTokens --image-max-tokens $ImageMaxTokens
