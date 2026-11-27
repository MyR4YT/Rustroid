/*
 * Catroid: An on-device visual programming system for Android devices
 * Copyright (C) 2010-2026 The Catrobat Team
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 */
package org.catrobat.catroid.test.rust;

import org.catrobat.catroid.formulaeditor.Formula;
import org.catrobat.catroid.formulaeditor.FormulaElement;
import org.catrobat.catroid.formulaeditor.InterpretationException;
import org.catrobat.catroid.formulaeditor.Operators;
import org.catrobat.catroid.rust.RustroidBridge;
import org.junit.Test;
import org.junit.runner.RunWith;

import androidx.test.ext.junit.runners.AndroidJUnit4;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

@RunWith(AndroidJUnit4.class)
public class RustroidFormulaTest {
	@Test
	public void constantFormulaRunsThroughNativeLibrary() throws InterpretationException {
		assertTrue(RustroidBridge.isAvailable());
		assertEquals("0.1.0", RustroidBridge.version());

		FormulaElement root = new FormulaElement(FormulaElement.ElementType.OPERATOR,
				Operators.PLUS.toString(), null);
		FormulaElement multiplication = new FormulaElement(FormulaElement.ElementType.OPERATOR,
				Operators.MULT.toString(), root);
		root.setLeftChild(new FormulaElement(FormulaElement.ElementType.NUMBER, "1", root));
		root.setRightChild(multiplication);
		multiplication.setLeftChild(new FormulaElement(FormulaElement.ElementType.NUMBER, "2",
				multiplication));
		multiplication.setRightChild(new FormulaElement(FormulaElement.ElementType.NUMBER, "3",
				multiplication));

		assertEquals(7.0, new Formula(root).interpretDouble(null), 0.0);
	}
}
