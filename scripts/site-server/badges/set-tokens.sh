#!/bin/bash
# Asks the owner for the bot's tokens, keeps them for root only and starts the
# bot. Nothing typed here is shown or logged. Run again to change a token.
set -euo pipefail
file=/etc/qiro-badges.env
crypto=$(sed -n 's/^CRYPTO_TOKEN=//p' "$file" 2>/dev/null || true)
echo "Вставь токен бота из @BotFather (правая кнопка мыши) и нажми Enter."
echo "Символы не видны, так и должно быть."
read -rs bot
echo
if [[ ! $bot =~ ^[0-9]+:[A-Za-z0-9_-]{30,}$ ]]; then
    echo "Это не похоже на токен бота. Ничего не изменено, запусти ещё раз."
    exit 1
fi
echo "Вставь токен @CryptoBot (Crypto Pay). Его пока нет? Просто нажми Enter."
read -rs typed
echo
if [[ -n $typed && ! $typed =~ ^[0-9]+:[A-Za-z0-9_-]+$ ]]; then
    echo "Это не похоже на токен Crypto Pay. Ничего не изменено, запусти ещё раз."
    exit 1
fi
umask 077
printf 'BOT_TOKEN=%s\nCRYPTO_TOKEN=%s\n' "$bot" "${typed:-$crypto}" >"$file.new"
mv "$file.new" "$file"
echo "Сохранено. Запускаю бота, первый раз это до пары минут..."
systemctl enable --quiet qiro-badges
systemctl restart qiro-badges || true
sleep 8
if systemctl is-active --quiet qiro-badges; then
    echo "Готово: бот работает. Напиши ему /start."
else
    echo "Бот не запустился. Скорее всего, токен неверный или отозван."
    exit 1
fi
