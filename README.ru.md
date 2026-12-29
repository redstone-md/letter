<div align="center">

<img src="docs/assets/banner.svg" alt="Letter: лёгкий почтовый клиент с режимом мессенджера" width="100%">

[English](README.md) · **Русский**

[![CI](https://github.com/redstone-md/letter/actions/workflows/ci.yml/badge.svg)](https://github.com/redstone-md/letter/actions/workflows/ci.yml)

Letter — нативный почтовый клиент для macOS, Linux и Windows. Он показывает
одну и ту же почту как обычный ящик или как чаты, фильтрует спам на вашем
компьютере и расширяется модулями, которые не нужно собирать, в том числе с ИИ.

</div>

> [!NOTE]
> Ранняя разработка. Для входа в Outlook нужен [идентификатор
> клиента Microsoft](docs/domains/accounts.md#registering-letter).

![Режим мессенджера в тёмной теме](docs/assets/messenger.png)

## Содержание

- [Возможности](#возможности)
- [Быстрый старт](#быстрый-старт)
- [Использование](#использование)
- [Конфигурация](#конфигурация)
- [Структура проекта](#структура-проекта)
- [Документация](#документация)
- [Как внести вклад](#как-внести-вклад)
- [Лицензия](#лицензия)

## Возможности

- **Два вида одного ящика:** папки и ветки или отдельный чат с каждым человеком.
- **Все аккаунты вместе:** общие входящие для всех ящиков или каждый по отдельности.
- **HTML-письма как задумано:** рисуются без браузера, скриптов и слежки.
- **Вложения:** открывайте, сохраняйте и отправляйте файлы или перетаскивайте их на письмо или чат.
- **Плавно везде:** списки, страницы и прокрутка колесом движутся на пружинах; анимации отключаются одной настройкой.
- **Личный фильтр спама:** учится на вашем компьютере на том, что вы делаете с письмами.
- **Модули без сборки:** скопируйте папку и включите переключатель. Перезапуск не нужен.
- **ИИ на ваших условиях:** краткое содержание и черновики ответов от локальной модели или любого API, совместимого с OpenAI. По умолчанию выключен.
- **MCP в обе стороны:** модули работают как MCP-серверы, а сам Letter может отдавать почту ИИ-клиентам только на чтение.
- **Лёгкий переезд:** аккаунты переносятся из Thunderbird и Mailspring.
- **Приватность по умолчанию:** без телеметрии, картинки из сети только по вашей просьбе, пароли в системном хранилище ключей.

![Почтовый режим в светлой теме](docs/assets/mail.png)

## Быстрый старт

Понадобятся стабильный Rust и
[системные библиотеки](docs/getting-started.md#prerequisites).

```bash
git clone https://github.com/redstone-md/letter.git
cd letter
cargo run -- --demo
```

Демо откроется с примерами писем и ничего не запишет на диск.

## Использование

```bash
cargo run --release
```

Letter спросит адрес и пароль или найдёт аккаунты в Thunderbird и Mailspring.
Gmail, iCloud, Outlook, Seznam и другие сервисы
настраиваются по одному адресу. Подробнее:
[подключение ящика](docs/getting-started.md#connecting-a-mailbox),
[клавиши](docs/getting-started.md#shortcuts) и
[модули](docs/domains/modules.md).

## Конфигурация

На странице настроек есть темы, плотность, размер текста, язык, спам, модули и
ИИ. Те же параметры, свои темы и переменные окружения описаны в
[docs/configuration.md](docs/configuration.md).

## Структура проекта

```
crates/
├── letter-app/       # интерфейс на GPUI и сборка зависимостей
├── letter-mail/      # письма, хранилище SQLite, IMAP, SMTP
├── letter-attention/ # какие письма требуют внимания и почему (в работе)
├── letter-work/      # дела и решения в work.db (в работе)
├── letter-html/      # рисует HTML-письма
├── letter-accounts/  # аккаунты и секреты
├── letter-spam/      # обучаемый фильтр спама
├── letter-modules/   # модули, ИИ-помощник, MCP
├── letter-import/    # Thunderbird и Mailspring
├── letter-settings/  # настройки и темы
└── letter-core/      # пути и файлы
examples/modules/     # модуль, который можно скопировать
```

## Документация

- [Начало работы](docs/getting-started.md)
- [Архитектура](docs/architecture.md)
- [Что требует вашего внимания](docs/attention.ru.md)
- [Конфигурация](docs/configuration.md)
- [Модули, ИИ и MCP](docs/domains/modules.md)
- [Решения (ADR)](docs/adr/)
- [История изменений](CHANGELOG.md)

## Как внести вклад

1. Создайте ветку `feature/short-description` ([Conventional Branch](https://conventional-branch.github.io/)).
2. Оформляйте коммиты по [Conventional Commits](https://www.conventionalcommits.org/): `feat(scope): add something`.
3. Запустите [проверки](docs/getting-started.md#checks).
4. Откройте pull request в `main`.

## Лицензия

Лицензия ещё не выбрана, поэтому все права защищены. Встроенный шрифт Onest
распространяется по SIL Open Font License, иконки Lucide — по ISC. Числа слов для
второго мнения взяты из моделей под [лицензией MIT](crates/letter-attention/tools/second_opinion/LICENSES.md).
