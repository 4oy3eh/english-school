import { useQueryClient } from "@tanstack/react-query";
import { getListCardsQueryKey, getListDecksQueryKey } from "../api/generated/api.ts";

/**
 * Refetches a deck's cards and the deck list (its card counts) after the
 * cards changed; resolves once both are fresh.
 */
export function useRefreshDeck(deckId: number): () => Promise<void> {
  const queryClient = useQueryClient();
  return async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: getListCardsQueryKey(deckId) }),
      queryClient.invalidateQueries({ queryKey: getListDecksQueryKey() }),
    ]);
  };
}
