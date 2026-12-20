# KiPass

[English](README.md) · Русский · [Français](README.fr.md)

![Главное окно KiPass](docs/screenshots/main.png)

KiPass — менеджер паролей, который работает с базами KeePass. Исходный код открыт. Программа открывает и сохраняет
те же файлы `.kdbx`, что и KeePass 2 (KDBX 3.1 и 4.x). Поэтому можно держать одну базу
и пользоваться ею и в KeePass, и в KiPass.

Все программы KiPass используют одно общее ядро на Rust. База ведёт себя одинаково в любой системе.
Интерфейс есть на английском, русском и французском языках. Язык выбирается по языку системы.

## Программы

| Программа | Системы | Страница |
|---|---|---|
| KiPass | Linux, Windows, macOS | [Компьютер](docs/desktop.ru.md) |
| KiPass | Android, iPhone | [Телефон](docs/mobile.ru.md) |
| `kipass-agent` | Linux, macOS, Windows | [Доступ для ИИ-агентов](docs/agents.ru.md) |

## Скачать

Все файлы лежат на [странице релизов](https://github.com/Mourat/kipass/releases). У каждой программы свой тег:

| Программа | Тег |
|---|---|
| Linux | `vX.Y.Z` |
| Android | `android-vX.Y.Z` |
| Windows | `windows-vX.Y.Z` |
| macOS | `macos-vX.Y.Z` |

- iPhone: пока приложение нужно собрать из исходников. App Store появится позже. См. [Телефон](docs/mobile.ru.md).
- Android в Google Play: скоро.

## Конфиденциальность

См. [docs/PRIVACY.md](docs/PRIVACY.md).

## Лицензия

GNU General Public License версии 2 или (на ваш выбор) любой более поздней версии. См. `LICENSE`.
Внешний вид и формат файлов повторяют KeePass 2 (автор Dominik Reichl), у которого та же лицензия.
KiPass не связан с проектом KeePass и не одобрен им.

## Авторы значков

Значки — Material Symbols от Google (лицензия Apache 2.0). Номера значков в базе не меняются, поэтому KeePass показывает свои значки.
