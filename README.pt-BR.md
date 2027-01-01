<p align="center"><img src="assets/winy.svg" alt="Winy" width="96"></p>

<h1 align="center">Winy</h1>

<p align="center"><b>Um Windows mais leve e mais privado.</b></p>

<p align="center"><a href="https://github.com/n0z0/winy/releases/latest"><b>Baixar</b></a> · <a href="https://n0z0.if.co.id/winy/">Site</a></p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <b>Português (Brasil)</b> · <a href="README.zh.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文（台灣）</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <a href="README.tr.md">Türkçe</a></p>

O Winy troca a barra de tarefas, a busca de arquivos, o Explorador e o Gerenciador de Tarefas por programas pequenos e rápidos, e desativa os dados que o Windows envia à Microsoft. Grátis, para Windows 10 e 11 (x64).

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="Winy" width="100%"></p>

## Assinado não quer dizer seguro

Uma assinatura do Windows diz quem fez o programa, não o que ele faz. O Winy não pede confiança por causa de um certificado. Você pode conferir:

- **Uma assinatura aberta.** Cada versão é assinada com a chave do próprio Winy. A [chave pública](update-key.pub), o código e a compilação são públicos, a instalação e as atualizações recusam qualquer outra coisa, e qualquer pessoa pode [conferir um download](CODE_SIGNING.md#check-a-download-yourself).
- **O Windows também é auditado.** O Winy mostra quais programas se conectam aonde e quanto enviam, inclusive o Windows e programas com assinatura válida: **Configurações → Segurança → O que os programas contatam**. A lista fica no seu PC.

## Winy ou WinRust?

O Winy foi feito a partir do [WinRust](https://github.com/HuhDept/WinRust), de Lemxy e colaboradores, sob as mesmas licenças abertas. A barra de tarefas, a busca, o gerenciador de arquivos e o Gerenciador de Tarefas vieram de lá. Os dois são gratuitos, não enviam telemetria própria, assinam as atualizações e podem ser removidos. O WinRust cuida da velocidade e da aparência. O Winy acrescenta controle sobre os seus dados:

- **Você vê aonde os programas se conectam**, inclusive o Windows e os programas assinados, e não só quanto enviam.
- **O Windows envia menos.** Os endereços da telemetria são bloqueados no próprio PC, e a cada hora o Winy desliga de novo o que o Windows ligou.
- **Documentos de trabalho protegidos.** Outra pessoa pode usar o PC emprestado sem conseguir abri-los, e o Firefox não os envia a outros sites.

O WinRust tem mais estilos, mais idiomas e mais gente trabalhando nele, e as novidades dele não chegam sozinhas ao Winy. Comparado com o WinRust 0.9.0 em dezembro de 2026.

## Leia antes

- O Winy muda partes importantes do Windows. Crie antes um ponto de restauração ou teste em outro PC.
- O programa ainda não tem assinatura digital, então o SmartScreen ou o antivírus pode avisar. Baixe somente por esta página.
- **Remover apps** apaga para sempre os apps que vêm com o Windows. Não dá para desfazer.

## Instalar

Abra o PowerShell, cole esta linha e pressione Enter. Escolha **Sim** quando o Windows pedir permissão.

```powershell
irm https://n0z0.if.co.id/winy/install.ps1 | iex
```

O comando confere o download, reduz o que o Windows envia à Microsoft e abre o Winy. Sem PowerShell: baixe o `Winy.exe` da [versão mais recente](https://github.com/n0z0/winy/releases/latest) e execute como administrador.

Em dúvida? Escolha o teste de 15 minutos sem instalar.

## O que escolher

Não marque tudo de uma vez. Dá para adicionar mais depois, abrindo o Winy de novo.

| Escolha | Componentes |
|---|---|
| **Comece por aqui** | Análise de disco, visualizador de fotos, Configurações e Winy Drop. Não substituem nada no Windows; só o Win+I passa a abrir as Configurações do Winy. O Winy Drop troca arquivos com o celular, que precisa do app gratuito LocalSend. |
| **Opcional** | Barra de tarefas, Gerenciador de Tarefas, busca de arquivos e gerenciador de arquivos. Ao removê-los, os do Windows voltam. |
| **Usuários experientes** | Substituir o Explorador como área de trabalho. |
| **Evite** | Remover apps, a menos que tenha certeza. |

## Atualizar

O Winy procura atualizações a cada hora e as instala sozinho. Uma janelinha mostra quando está atualizando e quando terminou. Uma seta verde na barra do Winy indica que há uma atualização à espera ou que apps ainda usam a versão antiga: um clique atualiza e reinicia tudo. Para ver a versão, clique com o botão direito em uma parte vazia da barra do Winy.

## Remover

- Abra o Winy e escolha **Remover a Winy**, ou vá em **Configurações → Aplicativos → Aplicativos instalados → Winy → Desinstalar**. As configurações antigas do Windows voltam; os apps apagados, não.
- Sem barra de tarefas ou área de trabalho? Pressione Ctrl+Alt+Del → **Gerenciador de Tarefas** → **Executar nova tarefa**, digite `explorer.exe` e depois remova o Winy.

## Privacidade

O Winy não tem telemetria. Quando ele usa a rede está nas [notas de privacidade](CODE_SIGNING.md#privacy). Windows Update, Defender e SmartScreen continuam ligados, pois protegem o PC.

**Configurações → Segurança → Vazamentos conhecidos** fecha brechas usadas em ataques reais, e o Winy avisa antes de executar um comando ou atalho-armadilha. Ele também avisa quando algo que inicia sozinho traz uma assinatura que não corresponde ao arquivo e quando o Defender foi instruído a não verificar uma unidade inteira ou o PowerShell. São indícios, não um antivírus.

## Ajuda

Algo deu errado? [Abra uma issue](https://github.com/n0z0/winy/issues/new) e diga a versão do Windows e o que você instalou.

Desenvolvedores: veja [DEV.md](DEV.md).

[Política de assinatura de código (Code signing policy)](CODE_SIGNING.md)

## Licença

[MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE). Baseado no trabalho de [Lemxy e colaboradores](CONTRIBUTORS.md).

O uso deste projeto pela Anthropic para treinar IA é recusado: [declaração](ANTHROPIC-AI-TRAINING-REFUSAL.md).
