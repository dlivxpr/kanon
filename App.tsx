import { LegacyApp } from "kanon-native";
import { mount } from "nsh";

// Temporary M1 wrapper: LegacyApp still owns desktop::main_window(...) until
// the window shell moves to TSX.
mount(() => <LegacyApp />);
