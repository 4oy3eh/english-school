import { createContext } from "react";
import { IMAGE } from "../assets.ts";

/**
 * The classes of a question's own picture: `IMAGE`, or in a part whose
 * pool above the questions has pictures, the pool pictures' size
 * (`POOL_PICTURE`), set by the section.
 */
export const QuestionPictureClass = createContext(IMAGE);
