<div align="center">

<p>
<picture>
  <source media="(prefers-reduced-motion: no-preference) and (prefers-color-scheme: dark)" srcset="docs/assets/banner-dark-ru-motion.webp">
  <source media="(prefers-reduced-motion: no-preference)" srcset="docs/assets/banner-light-ru-motion.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark-ru.webp">
  <img src="docs/assets/banner-light-ru.webp" alt="Letter достаёт из кучи письма, которые ждут вас. Жёлтые ленты ведут от трёх писем в куче к их срокам в окне программы" width="100%">
</picture>
</p>

[English](README.md) · **Русский**

[![CI](https://img.shields.io/github/actions/workflow/status/redstone-md/letter/ci.yml?branch=main&style=flat-square&label=CI&labelColor=1b2550)](https://github.com/redstone-md/letter/actions/workflows/ci.yml)
[![Выпуск](https://img.shields.io/github/v/release/redstone-md/letter?include_prereleases&style=flat-square&label=release&labelColor=1b2550&color=1d4fd7)](https://github.com/redstone-md/letter/releases)
[![Лицензия: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-1d4fd7?style=flat-square&labelColor=1b2550)](LICENSE)
[![Системы: Windows, macOS, Linux](https://img.shields.io/badge/platforms-Windows_%7C_macOS_%7C_Linux-1d4fd7?style=flat-square&labelColor=1b2550)](docs/install.md)

Letter — нативный почтовый клиент для Windows, macOS и Linux, написанный на Rust и [GPUI](https://www.gpui.rs).<br>
Он читает все ваши ящики и выносит вперёд то, что ждёт ответа или действия: со сроком и причиной.

<p>
<a href="https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-windows-x64-setup.exe"><img src="docs/assets/download/windows-ru.svg" alt="Скачать для Windows 10 и 11" width="300"></a>
<a href="https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-macos-arm64.dmg"><img src="docs/assets/download/mac-apple-ru.svg" alt="Скачать для Mac на чипе M" width="300"></a>
<a href="https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-macos-x64.dmg"><img src="docs/assets/download/mac-intel-ru.svg" alt="Скачать для Mac на Intel" width="300"></a>
<a href="https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-linux-x64.deb"><img src="docs/assets/download/ubuntu-ru.svg" alt="Скачать для Ubuntu и Debian" width="300"></a>
<a href="https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-linux-x64.tar.gz"><img src="docs/assets/download/linux-ru.svg" alt="Скачать для другого Linux" width="300"></a>
</p>

<p>Какой у вас Mac? Меню Apple, <b>Об этом Mac</b>: в строке <b>Чип</b> написано Apple M… или в строке <b>Процессор</b> — Intel.<br>
<a href="#скачать"><b>Что нажать после скачивания</b></a> · <a href="https://redstone-md.github.io/letter/ru/"><b>Посмотреть Letter в деле на сайте</b></a></p>

[Сайт](https://redstone-md.github.io/letter/ru/) · [Как&nbsp;это&nbsp;работает](#как-это-работает) · [Скачать](#скачать) · [Возможности](#возможности) · [Быстрый&nbsp;старт](#быстрый-старт) · [Использование](#использование) · [Конфигурация](#конфигурация)<br>
[Приватность](#приватность) · [Структура&nbsp;проекта](#структура-проекта) · [Документация](#документация) · [Как&nbsp;внести&nbsp;вклад](#как-внести-вклад) · [Лицензия](#лицензия)

</div>

> [!IMPORTANT]
> **0.0.5 — ранняя версия.** Не отказывайтесь пока от своей почтовой программы.
>
> - Letter может пропустить важное письмо. В последней проверке на выдуманной почте незамеченными остались 6 важных писем из 652. Прежде чем полагаться на Letter, сделайте [пробный прогон](#пробный-прогон).
> - Примерно из 60 писем в день в «Непонятных» остаётся от 7 до 18 строк, и решать по ним вам.
> - На Windows с Letter почти никто ещё не работал, а на macOS прошли только автоматические проверки.

## Как это работает

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/now-dark-ru.webp">
  <img src="docs/assets/now-light-ru.webp" alt="Страница «Сейчас»: шесть дел и сколько времени осталось, ниже пять непонятных писем и шкала всей почты со вчерашнего вечера" width="100%">
</picture>
</p>

Каждое входящее письмо Letter относит к одному месту. На сервере письмо остаётся в своей папке.

| Место | Что там |
|---|---|
| **За&nbsp;мной** | Знакомый отправитель или тот, кого вы отметили как важного, пишет о возможной потере, называет срок и чего-то просит или задаёт вопрос. Это дело: оно закрывается, когда вопрос решён, а не когда письмо прочитано. |
| **Непонятные** | Letter не понял письмо или не может подтвердить отправителя. Оно остаётся на виду, пока вы не решите. |
| **Отложенные** | То, что вы отложили до срока или до ответа. |
| **Заглушённые** | Повторяющиеся уведомления и рассылки. Только после того, как вы увидели, какие письма за 90 дней были бы заглушены. |
| **Остальная почта** | Письма, которые ничего от вас не требуют. Они лежат в ящике. |

Правила находят потери, сроки и вопросы на 39 европейских языках. Английский, русский, украинский и чешский охвачены полностью; на остальных 35 в «Непонятных» остаётся больше обычной почты. Небольшая модель внутри программы указывает на фразы, которых нет в списках слов. Всё это работает на вашем компьютере. Порядок решений, измерения и то, что Letter может пропустить, описаны в разделе [«Что требует вашего внимания»](docs/attention.ru.md).

## Скачать

Кнопки в начале страницы сразу скачивают файл. Дальше:

### Windows

[`letter-0.0.5-windows-x64-setup.exe`](https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-windows-x64-setup.exe) для Windows 10 (1903 и новее) и 11, x64

1. Откройте скачанный файл.
2. Появится окно «Система Windows защитила ваш компьютер»: нажмите **Подробнее**, затем **Выполнить в любом случае**.
3. Выберите **Установить только для меня**: права администратора не нужны.
4. Нажимайте **Далее**, в конце **Завершить**. Letter запустится и [поможет начать](#первый-запуск). Потом его можно открыть из меню «Пуск».

Новая версия ставится поверх старой так же, почта и настройки остаются. Удалить Letter можно в параметрах Windows, в разделе **Приложения**.

Без установки: [`letter-0.0.5-windows-x64.zip`](https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-windows-x64.zip) — переносная версия. Распакуйте архив и запустите **letter.exe**.

### Mac

[`letter-0.0.5-macos-arm64.dmg`](https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-macos-arm64.dmg) для чипов M, [`letter-0.0.5-macos-x64.dmg`](https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-macos-x64.dmg) для Intel, оба для macOS 12 и новее

1. Откройте файл. В его окне перетащите Letter по стрелке в папку **Applications** («Программы»).
2. Запустите Letter. macOS скажет, что не может проверить программу: нажмите **Готово**.
3. Откройте **Системные настройки**, **Конфиденциальность и безопасность**, прокрутите вниз и нажмите **Все равно открыть** рядом с Letter. Кнопка видна около часа после второго шага.

В macOS 14 и старше вместо этого нажмите на Letter в папке **Программы** правой кнопкой мыши и выберите **Открыть**.

### Linux

[`letter-0.0.5-linux-x64.deb`](https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-linux-x64.deb) для Ubuntu 22.04, Debian 12 и новее, x64. В папке со скачанным файлом:

```bash
sudo apt install ./letter-0.0.5-linux-x64.deb
```

[`letter-0.0.5-linux-x64.tar.gz`](https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-linux-x64.tar.gz) для других систем с glibc 2.35 и новее: распакуйте архив и запустите `letter`.

### Полезно знать

- Windows и macOS предупреждают, потому что программы пока не подписаны: подпись стоит денег каждый год. На [странице выпуска](https://github.com/redstone-md/letter/releases/tag/v0.0.5) лежит `SHA256SUMS` для проверки скачанного файла.
- Letter не запускается или окно пустое? Подробности для каждой системы есть в разделе [Installing](docs/install.md) (на английском).
- Для входа в Outlook нужен [собственный идентификатор клиента](docs/domains/accounts.md#registering-letter) от Microsoft.
- Версия 0.0.1 сама не обновляется. Следующие раз в день ищут [новую версию](docs/domains/updates.md) и предлагают её.

## Возможности

### Дело показывает, на чём оно основано

Карточка рядом с письмом цитирует слова, по которым появилось дело: срок, что будет иначе, где ответить. Напоминания приходят до срока. Если Letter ошибся, под карточкой можно исправить дату или сказать, что это не дело.

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/case-dark-ru.webp">
  <img src="docs/assets/case-light-ru.webp" alt="Жалоба от хостинга и её карточка: остался 21 час, цитата со сроком, последствие, кнопка панели хостинга и причины" width="100%">
</picture>
</p>

### Один ящик: письмами или чатами

Папки и ветки или отдельный чат с каждым человеком. Сроки видны и там и там.

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/messenger-dark-ru.webp">
  <img src="docs/assets/messenger-light-ru.webp" alt="Мессенджер: слева люди, справа чат о вёрстке журнала, под последним сообщением флажок «чт»" width="100%">
</picture>
</p>

### Ещё

- **Письма на других языках.** <kbd>T</kbd> [переводит письмо](docs/domains/translation.md) на вашем компьютере: 34 европейских языка в обе стороны. Каждый язык скачивается один раз и только с вашего согласия. Перевод машинный: смысл понятен, а оригинал всегда под той же клавишей.
- **Много писем сразу.** План показывает, сколько писем, чьи они и что останется на месте, потому что может вас касаться. Отменить можно в течение 30 дней.
- **Письма ко времени.** Отправляйте позже (Letter должен быть запущен), отвечайте на приглашения прямо в карточке, начинайте с готового ответа. Каждое письмо ждёт 10 секунд, и его можно вернуть.
- **Одно поле для всего.** <kbd>Ctrl</kbd>+<kbd>K</kbd> находит письма, файлы, людей и команды в любой раскладке и при опечатках.
- **HTML-письма без браузера.** Скрипты не выполняются, а картинки из интернета загружаются только с вашего разрешения.
- **Все ящики вместе.** Общие входящие или каждый ящик отдельно. Аккаунты переносятся из Mailspring и Thunderbird вместе с паролями.
- **Модули, ИИ и MCP.** [Модуль](docs/domains/modules.md) — это папка и переключатель. ИИ-помощник по умолчанию выключен и обращается к локальной модели, если вы не укажете другую. По MCP другие программы могут читать отмеченные вами ящики, и только читать.

<details>
<summary><b>Картинка:</b> план перед отправкой 534 писем в архив</summary>
<br>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/bulk-dark-ru.webp">
  <img src="docs/assets/bulk-light-ru.webp" alt="В архив 534 из 552: отмечены рассылки, уведомления и остальные письма; 18 писем, которые могут вас касаться, программа не трогает" width="100%">
</picture>
</details>

<details>
<summary><b>Картинка:</b> приглашение, которое перенесли</summary>
<br>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/invitation-dark-ru.webp">
  <img src="docs/assets/invitation-light-ru.webp" alt="Карточка приглашения: время пересчитано из токийского, указано прежнее время, кнопки «Принять», «Может быть» и «Отклонить»" width="100%">
</picture>
</details>

## Быстрый старт

Так Letter собирается из исходного кода. Нужен стабильный Rust (проверено на 1.100), а в Debian и Ubuntu ещё и эти библиотеки:

```bash
sudo apt-get install build-essential libxkbcommon-dev \
  libxkbcommon-x11-dev libwayland-dev \
  libfontconfig-dev libfreetype-dev
```

Для macOS и Windows нужны [другие инструменты](docs/getting-started.md#prerequisites). Затем:

```bash
git clone https://github.com/redstone-md/letter.git
cd letter
cargo run -- --demo
```

Демо открывается с выдуманной почтой и не записывает письма на диск. `cargo run --release` запускает Letter для вашей почты.

## Использование

### Первый запуск

Letter поздоровается и поможет настроить почту, по одному вопросу на странице:

1. **Почта.** Letter найдёт на компьютере аккаунты Mailspring и Thunderbird и перенесёт те, что вы отметите. Пароли тоже переносятся, если их удаётся прочитать; из Mailspring на Linux это бывает редко. В аккаунты со входом через Google или Microsoft нужно войти заново.
2. **Старая почта.** Считать непрочитанные письма с сегодняшнего дня, с другого дня или все.
3. **Оповещения.** Что в них видно и когда они молчат.
4. **Когда окно закрыто.** Следить ли за почтой и без него.

Потом можно пройти экскурсию: пять шагов на выдуманных письмах. Всё это можно отложить и найти позже в настройках, в разделе **О программе**.

### Подключение ящика

Введите адрес. Letter знает серверы [Gmail, iCloud, Outlook, Seznam и других служб](docs/domains/accounts.md#mail-services), в том числе для доменов компаний. В Gmail входят на странице Google. Некоторым службам нужен [пароль приложения](docs/getting-started.md#connecting-a-mailbox): подсказка рядом с формой покажет, где его создать и что проверить, если его не приняли.

### Пробный прогон

Пробный прогон проверяет правила на вашей настоящей почте и пишет отчёт на ваш компьютер. Он только читает: на сервере ничего не помечается, не перемещается и не отправляется. Подключите ящик, выйдите из Letter и начните с десяти минут:

```bash
letter dry-run --minutes 10
```

Проверьте, нет ли письма, которое требовало вашего внимания, но не попало в дела. В терминале Windows программа называется `letter-cli`; путь на macOS указан в разделе [Installing](docs/install.md#macos), а в исходном коде команда выглядит так: `cargo run -- dry-run`. [Все параметры](docs/getting-started.md#dry-run).

### Клавиши

| Клавиши | Действие |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>1</kbd>&nbsp;<kbd>2</kbd>&nbsp;<kbd>3</kbd> | «Сейчас», почта, мессенджер |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Найти письма, файлы, людей и команды |
| <kbd>D</kbd> | Готово: дело закрыто, письмо остаётся на месте |
| <kbd>L</kbd> | Отложить до срока или до ответа |
| <kbd>N</kbd> | За мной: письмо становится делом |
| <kbd>W</kbd> | Почему оно здесь |
| <kbd>R</kbd> | Ответить |
| <kbd>E</kbd> | В архив |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> | Отменить |
| <kbd>F1</kbd> | Клавиши, которые работают здесь |

На macOS вместо <kbd>Ctrl</kbd> нажимайте <kbd>Cmd</kbd>. [Все клавиши](docs/getting-started.md#shortcuts).

## Конфигурация

Настройки разложены по десяти разделам: от языка и тем до оповещений, модулей, ИИ и ваших данных. Интерфейс переведён на [39 европейских языков](docs/interface-languages.md); сначала Letter берёт язык системы. Файлы можно править и вручную, пока Letter закрыт:

| Система | Конфигурация | Данные |
|---|---|---|
| Linux | `~/.config/letter` | `~/.local/share/letter` |
| macOS | `~/Library/Application Support/md.Redstone.Letter` | там же |
| Windows | `%APPDATA%\Redstone\Letter\config` | `%LOCALAPPDATA%\Redstone\Letter\data` |

С `LETTER_HOME` и то и другое хранится в папке, которую вы выберете. Все параметры, свои темы и остальные переменные описаны в разделе [Configuration](docs/configuration.md).

## Приватность

У Letter нет ни телеметрии, ни собственного сервера. Вот с кем он соединяется:

| С кем | Когда |
|---|---|
| Ваши почтовые серверы | Чтобы читать, отправлять и выполнять ваши действия. Открытое письмо помечается там прочитанным. [Все изменения на сервере](docs/domains/mail.md#changes) |
| Microsoft или Google | Когда вы входите на их странице и когда этот вход продлевается |
| GitHub | Раз в день, чтобы узнать о [новой версии](docs/domains/updates.md), и чтобы скачать её с вашего согласия. Выключается в настройках |
| DNS | Чтобы узнать почтовую службу домена. За ключами отправителей — если вы включили проверку подписей или отписываетесь |
| Серверы, указанные в письме | За картинками, стилями и шрифтами, когда вы разрешили картинки, и для отписки, когда вы её нажали |
| Адрес, с которого скачиваются языки | Когда вы первый раз переводите письмо с нового языка и нажимаете «Скачать». О письмах туда ничего не передаётся |
| Адрес ИИ | Только если помощник включён. По умолчанию это модель на вашем компьютере |

Модули и подключённые программы выключены, пока вы их не включите. Модуль — это программа с вашими правами, и он [не изолирован](docs/domains/modules.md#install).

Пароли лежат в системном хранилище ключей. Локальная копия почты не зашифрована.

## Структура проекта

```
crates/
├── letter-app/       # интерфейс на GPUI и связь всех частей
├── letter-mail/      # письма, хранилище SQLite, IMAP, SMTP
├── letter-attention/ # какие письма требуют внимания и почему
├── letter-work/      # дела, решения, оповещения и черновики
├── letter-html/      # рисует HTML-письма
├── letter-accounts/  # аккаунты и секреты
├── letter-spam/      # обучаемый фильтр спама
├── letter-modules/   # модули, ИИ-помощник, MCP
├── letter-import/    # Thunderbird и Mailspring
├── letter-settings/  # настройки и темы
├── letter-language/  # языки интерфейса
├── letter-updates/   # новые версии: поиск, проверка, установка
├── letter-translate/ # перевод писем
├── letter-translator/ # его вспомогательный процесс
└── letter-core/      # пути и файлы
examples/modules/     # модуль, который можно скопировать
packaging/            # пакеты для всех систем и их проверка
site/                 # сайт, собран на volt.rs
```

## Документация

Документы на английском, кроме раздела [«Что требует вашего внимания»](docs/attention.ru.md).

- **Работа с Letter:** [установка](docs/install.md), [начало работы](docs/getting-started.md), [конфигурация](docs/configuration.md), [перенос данных](docs/domains/transfer.md)
- **Как он решает:** [что требует вашего внимания](docs/attention.ru.md), [дела и правила](docs/domains/attention.md), [языки писем](docs/languages.md), [фильтр спама](docs/domains/spam.md)
- **Части:** [почта](docs/domains/mail.md), [написание писем](docs/domains/writing.md), [аккаунты](docs/domains/accounts.md), [модули, ИИ и MCP](docs/domains/modules.md)
- **Разработка:** [архитектура](docs/architecture.md), [решения](docs/adr/), [языки интерфейса](docs/interface-languages.md), [подготовка выпуска](docs/releasing.md), [история изменений](CHANGELOG.md)

## Как внести вклад

Сейчас полезнее всего отзывы с Windows и macOS: [создайте issue](https://github.com/redstone-md/letter/issues). Если хотите изменить код:

1. Создайте ветку `feature/short-description` ([Conventional Branch](https://conventional-branch.github.io/)).
2. Оформляйте коммиты по [Conventional Commits](https://www.conventionalcommits.org/): `feat(scope): add something`.
3. Запустите [проверки](docs/getting-started.md#checks).
4. Откройте pull request в `main`.

## Лицензия

Letter — свободная программа под [GNU General Public License версии 3](LICENSE). Кто распространяет изменённую версию, открывает и её код.

Встроенный шрифт Onest с греческими буквами из Inter распространяется по SIL Open Font License, иконки Lucide — по ISC. Числа слов для небольшой модели взяты из моделей под [лицензией MIT](crates/letter-attention/tools/second_opinion/LICENSES.md). Эти лицензии и лицензии библиотек видны в настройках: «О программе», «Лицензии».
