# O app instalado, usado como o usuário usa: um agendamento vence, o job roda e a cópia do
# relatório aparece em Downloads. Sem IA: aqui não há login em provedor nenhum.
param([Parameter(Mandatory)] [string] $Pasta)
$ErrorActionPreference = 'Stop'

$projeto = "$env:RUNNER_TEMP\projeto de teste"
New-Item -ItemType Directory $projeto -Force | Out-Null
git -C $projeto init -q
# Montada em pedaços: inteira, a própria trava de segredos barraria este arquivo.
$chave = 'AKIA' + 'IOSFODNN7ABCDEFG'
Set-Content "$projeto\a.js" "const chave = '$chave';"
git -C $projeto add .
git -C $projeto -c user.name=Teste -c user.email=t@t commit -qm a

$dados = "$env:RUNNER_TEMP\dados de uso"
New-Item -ItemType Directory $dados -Force | Out-Null
$tarefa = @{ pasta = $projeto; ia = $false; dependencias = $false; segredos = $true }
$agenda = @{
  id = 'a1'; nome = 'Uso: diário'; ativa = $true; dias = 0..6; hora = (Get-Date).AddMinutes(-1).ToString('HH:mm')
  atendida = (Get-Date).AddDays(-1).ToString('yyyy-MM-ddTHH:mm:sszzz'); tarefa = $tarefa
}
@{ idioma = 'pt-BR'; apresentado = $true; atualizar_sozinho = $false; agendas = @($agenda) } |
  ConvertTo-Json -Depth 8 | Set-Content "$dados\config.json"

$downloads = (New-Object -ComObject Shell.Application).NameSpace('shell:Downloads').Self.Path
$env:SENTINELA_DADOS = $dados
$app = Start-Process "$Pasta\sentinela-app.exe" -PassThru
try {
  $copia = $null
  foreach ($i in 1..60) {
    Start-Sleep 1
    $copia = Get-ChildItem "$downloads\Sentinela\Uso- diário\*\projeto de teste.html" -ErrorAction SilentlyContinue
    if ($copia) { break }
  }
  Get-Content "$dados\sentinela.log"
  if (-not $copia) { throw 'a cópia do relatório não apareceu em Downloads' }
  Write-Host "cópia: $($copia.FullName)"
  if ((Get-Content $copia -Raw) -notmatch 'AWS access key') { throw 'o relatório não traz o segredo do teste' }
  if ((Get-Content $copia -Raw).Contains($chave)) { throw 'o relatório mostra o valor do segredo' }
  if ($app.HasExited) { throw 'o app fechou sozinho' }
  if (Select-String -Path "$dados\sentinela.log" -Pattern 'pânico|tela:') { throw 'o registro tem um erro' }
} finally {
  Stop-Process $app -ErrorAction SilentlyContinue
}
