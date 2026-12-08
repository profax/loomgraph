<div align="center">

[English](README.md) | **Русский**

<img src="docs/readme/header.ru.png" alt="Symweave. Карта кода: агент спрашивает её, а не ищет по файлам">

</div>

Карта вашего кода, которую ИИ-агент спрашивает вместо того, чтобы читать файл за
файлом: кто вызывает эту функцию, как связаны две части, что сломает правка.

[![CI](https://github.com/profax/symweave/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/profax/symweave/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/profax/symweave)](https://github.com/profax/symweave/releases)

Одна команда показывает функцию, её код, что вызывает она и кто вызывает её. Вот
ответ для проекта [cobra](https://github.com/spf13/cobra), с сокращениями:

```
$ symweave explain legacyArgs
NODE args.go::legacyArgs (function, L28)

Code:
28  func legacyArgs(cmd *Command, args []string) error {
29      // no subcommand, always take args
30      if !cmd.HasSubCommands() {
31          return nil
32      }
    …
39  }

Calls (4):
  --> command.go::Command::CommandPath (method, L1465) at args.go:36 (via type)
  --> command.go::Command::HasParent (method, L1677) at args.go:35 (via type)
  …

Called by (1):
  <-- command.go::Command::Find (method, L757) at command.go:776 (via folder)
```

## Возможности

- **Ответ с файлом и строкой.** Функции, методы, типы, константы и заголовки
  документов, а между ними вызовы, импорты и наследование.
- **Видно, что заденет правка.** `impact` шаг за шагом идёт по вызывающим и
  называет тесты, которые доходят до этого кода, и документы, где он упомянут.
- **Без догадок.** Вызов связывается, только когда подходит ровно одно
  определение. Связи [сверены с компиляторами](#точность) на девяти проектах.
- **Код и документы вместе.** Заголовки Markdown входят в граф и связаны с
  файлами и функциями, которые в тексте названы.
- **Всегда свежий.** Граф перестраивается, когда файлы меняются. На 1500 файлах
  первая сборка занимает около 2 секунд, обновление около полусекунды.
- **Каждый раз одинаковый.** Граф строит разбор кода, а не модель, поэтому
  одинаковые файлы дают одинаковый граф. Модель может добавить связи документов
  с кодом, но только если вы попросите.
- **Работает с вашим агентом.** Claude Code, Antigravity, Codex, Gemini CLI и
  Cursor подключаются одной командой.

## Установка

1. Скачайте архив `symweave` для своего компьютера из
   [последнего выпуска](https://github.com/profax/symweave/releases/latest):

   | Система | Процессор | Чем кончается имя архива |
   | --- | --- | --- |
   | macOS | Apple silicon | `aarch64-apple-darwin.tar.gz` |
   | macOS | Intel | `x86_64-apple-darwin.tar.gz` |
   | Linux, WSL | Intel или AMD | `x86_64-unknown-linux-musl.tar.gz` |
   | Linux, WSL | Arm | `aarch64-unknown-linux-musl.tar.gz` |
   | Windows | Intel или AMD | `x86_64-pc-windows-msvc.zip` |

2. Положите программу в папку из `PATH`. В macOS, Linux и WSL выполните в папке
   с архивом:

   ```
   tar -xzf symweave-*.tar.gz
   mkdir -p ~/.local/bin
   mv symweave-*/symweave ~/.local/bin/
   ```

   В Windows нажмите на архив правой кнопкой, выберите **Извлечь все**,
   перенесите `symweave.exe` в папку вроде `C:\Users\you\bin` и добавьте эту
   папку в `Path` в окне **Изменение переменных среды текущего пользователя**.

3. Откройте новый терминал и подключите Symweave к своим агентам:

   ```
   symweave install
   ```

Что-то не получилось или хотите собрать из исходного кода? Смотрите
[Installing Symweave](docs/install.md). Эта и другие подробные страницы написаны
по-английски.

## Первые шаги

Запустите агента в репозитории git и спрашивайте о коде как обычно. Claude Code и
Antigravity узнают о графе в начале сессии, остальные агенты видят его в списке
своих инструментов.

Граф можно спросить и самому. Выполните в любой папке репозитория, граф
построится сам:

```
symweave query "how are orders saved"
```

Если знаете имена из кода, называйте их: `OrderClient` найдёт больше, чем «клиент
для заказов».

## Команды

| Команда | Что делает |
| --- | --- |
| `symweave query "<вопрос>"` | Находит код и документы, о которых вопрос |
| `symweave explain <имя>` | Показывает определение, его код и всё, что с ним связано |
| `symweave path <a> <b>` | Показывает, как связаны две части кода |
| `symweave impact <имя>` | Показывает, что заденет правка, вместе с тестами и документами |
| `symweave view` | Записывает граф веб-страницей, которую можно смотреть без сети |
| `symweave status` | Показывает, что есть в графе и какие файлы не прочитаны |
| `symweave link-docs` | Спрашивает модель, о каком коде каждый раздел документов |
| `symweave build [папка]` | Строит граф папки, под git или нет |
| `symweave mcp` | Запускает сервер MCP, к которому подключаются агенты |
| `symweave install`, `uninstall` | Подключает Symweave к агентам или отключает |
| `symweave update` | Обновляет Symweave сейчас |

Параметры, коды выхода и то, как складывается ответ, описаны в
[Commands in detail](docs/commands.md). Что `install` настраивает каждому агенту,
описано в [Agents](docs/agents.md).

## Языки

- **Код:** Rust, Go, TypeScript, JavaScript, Python, Java, Kotlin, Scala, Groovy,
  C, C++, Objective-C, C#, Swift, Dart, PHP, Ruby, Lua, Elixir, Zig, Bash и
  PowerShell
- **Веб и данные:** Astro, CSS и SQL
- **Настройки:** Nix, Terraform, скрипты `package.json` и процессы GitHub Actions
- **Документы:** Markdown

Что читается в каждом языке и когда вызов связывается, описано в
[What the graph holds](docs/graph.md).

## Точность

Каждый проект проиндексирован инструментами на основе компилятора или проверки
типов его языка, и вызовы в графе сверены с этим индексом. Точность это доля
вызовов графа, которые индекс подтверждает. Полнота это доля вызовов индекса,
которые нашёл граф.

| Проект | Язык | Точность | Полнота |
| --- | --- | --- | --- |
| Symweave | Rust | 99,9% | 95,6% |
| [ripgrep](https://github.com/BurntSushi/ripgrep) | Rust | 99,8% | 84,9% |
| [cobra](https://github.com/spf13/cobra) | Go | 99,9% | 99,5% |
| [ky](https://github.com/sindresorhus/ky) | TypeScript | 100,0% | 100,0% |
| [click](https://github.com/pallets/click) | Python | 98,1% | 94,0% |
| [ws](https://github.com/websockets/ws) | JavaScript | 95,9% | 94,3% |
| [postgresql-dart](https://github.com/isoos/postgresql-dart) | Dart | 91,1% | 93,4% |
| [picnic](https://github.com/JakeWharton/picnic) | Kotlin | 100,0% | 98,2% |
| [swift-argument-parser](https://github.com/apple/swift-argument-parser) | Swift | 99,0% | 96,6% |

Граф может пропустить вызов, поэтому перед правкой, которая ломает вызывающих,
поищите имя и обычным поиском. Остальные числа и команда, чтобы повторить замер,
есть в [How accuracy is measured](docs/accuracy.md).

## Приватность

Symweave работает на вашем компьютере и не собирает данных об использовании. В
сеть она выходит только за двумя вещами:

- **Обновления.** Раз в день она спрашивает у GitHub последний выпуск. О вас и
  вашем коде при этом ничего не отправляется.
- **`link-docs`, только когда вы его запускаете.** Разделы ваших документов
  Markdown и список файлов проекта уходят в Claude через ваш Claude Code. Файлы с
  кодом не отправляются.

Сам агент отправляет полученные ответы своей модели, как и файлы, которые читает.
Всё, что Symweave читает и пишет, перечислено в [SECURITY.md](SECURITY.md).

## Обновления

Программа из выпуска обновляется сама: раз в день, когда агент начинает сессию,
она скачивает новый выпуск, если он есть, и сверяет его с контрольной суммой.
Отключить это можно переменной `SYMWEAVE_NO_UPDATE=1`. Обновить вручную можно
всегда: `symweave update`.

## Участие

Сообщения об ошибках и pull request приветствуются: начните с
[CONTRIBUTING.md](CONTRIBUTING.md). Нашли уязвимость? Сообщите о ней закрыто, как
описано в [SECURITY.md](SECURITY.md).

## Благодарности

Symweave повторяет устройство
[Graphify](https://github.com/Graphify-Labs/graphify), авторы Safi Shamsi и
участники Graphify. Перенесённый из него код сохраняет уведомление, см.
[NOTICE](NOTICE).

## Лицензия

[Apache-2.0](LICENSE)

Начиная с 0.4.0 в каждом архиве лежат и лицензии библиотек, встроенных в
программу: `THIRD-PARTY-LICENSES.txt` и `COPYRIGHT-library.html`.
