/*
 * Catroid: An on-device visual programming system for Android devices
 * Copyright (C) 2010-2026 The Catrobat Team
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
 * GNU Affero General Public License for more details.
 */
package org.catrobat.catroid.stage;

import com.badlogic.gdx.graphics.g2d.TextureRegion;

import org.catrobat.catroid.common.LookData;

/** Compartilha os recursos nativos do look original sem compartilhar o estado de flip. */
public final class RustSharedLookData extends LookData {
	public RustSharedLookData(LookData source) {
		super(source.getName(), source.getFile());
		setPixmap(source.getPixmap());
		setTextureRegion(new TextureRegion(source.getTextureRegion()));
	}

	@Override
	public void dispose() {
		// A textura e o pixmap pertencem ao LookData original, não a este clone visual.
		clearCollisionInformation();
	}
}
