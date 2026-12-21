import { useQueryClient } from "@tanstack/react-query";
import { getListGroupsQueryKey, getListStudentsQueryKey } from "../api/generated/api.ts";

/** Re-reads the students and the groups after a change of either. */
export function useRefreshStudents(): () => Promise<void> {
  const queryClient = useQueryClient();
  return async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: getListStudentsQueryKey() }),
      queryClient.invalidateQueries({ queryKey: getListGroupsQueryKey() }),
    ]);
  };
}

/** The shortest password the server accepts. */
export const MIN_PASSWORD_LENGTH = 8;
