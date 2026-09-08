#!/usr/bin/env bash
# Wire Telegram paging end to end, from the two values only a human can mint.
#
#   TELEGRAM_BOT_TOKEN=... TELEGRAM_CHAT_ID=... scripts/development/wire-telegram-paging.sh
#
# Creating the bot is the one step that needs a person: message @BotFather in Telegram,
# /newbot, copy the token; then send your new bot one message and read your chat id from
# https://api.telegram.org/bot<TOKEN>/getUpdates (the "chat":{"id":...} number).
#
# Given those, this script does everything else and proves each step worked:
#   1. sends a live test message through the Telegram API (fails closed on a bad token/chat)
#   2. stores both values as GitHub Actions secrets for the CI alarm
#   3. dispatches the alarm's test-scream job so the *deployed* path is exercised, not
#      just the local one
#   4. prints the two commands that wire the same bot into the app's Alertmanager on the
#      development host, which currently pages into a local file sink nobody reads
#
# The token is a credential. This script never echoes it, and passes it to gh via stdin.
set -Eeuo pipefail

: "${TELEGRAM_BOT_TOKEN:?set TELEGRAM_BOT_TOKEN (from @BotFather)}"
: "${TELEGRAM_CHAT_ID:?set TELEGRAM_CHAT_ID (from getUpdates)}"
repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner)

echo "1/4 live test message through the Telegram API..."
curl -sS --fail --max-time 20 \
  "https://api.telegram.org/bot${TELEGRAM_BOT_TOKEN}/sendMessage" \
  --data-urlencode "chat_id=${TELEGRAM_CHAT_ID}" \
  --data-urlencode "text=🔔 RataHQ paging wired. This chat now receives CI failures, stuck queues, and (once Alertmanager is pointed here) application pages." >/dev/null
echo "    delivered — check your Telegram"

echo "2/4 storing GitHub Actions secrets on ${repo}..."
printf '%s' "$TELEGRAM_BOT_TOKEN" | gh secret set TELEGRAM_BOT_TOKEN --repo "$repo"
printf '%s' "$TELEGRAM_CHAT_ID"  | gh secret set TELEGRAM_CHAT_ID  --repo "$repo"
echo "    both set"

echo "3/4 dispatching the CI alarm's test-scream (proves the deployed path)..."
gh workflow run "CI alarm" --repo "$repo"
echo "    dispatched — a second Telegram message should arrive within ~1 minute"

echo "4/4 the application's Alertmanager still pages into a local sink. To point it at this"
echo "    same bot, on sabrang-dev-01:"
echo "      cd /opt/sabrang/ratahq/deploy/development"
echo "      cp alertmanager.telegram.yaml.example alertmanager.yaml   # then fill both placeholders"
echo "      chmod 600 alertmanager.yaml   # and set ALERTMANAGER_CONFIG=./alertmanager.yaml in .env"
echo "      docker compose -p sabrang-development restart alertmanager"
echo "    Rehearse with scripts/development/check-paging.sh."
echo
echo "WIRED — the machines can scream now."
